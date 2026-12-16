package app.tavren.tracklet.data

import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.NoRestoreKeys
import app.tavren.tracklet.model.RestoreKeys
import app.tavren.tracklet.model.Session
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.network.TrackletApi
import kotlin.time.Clock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

sealed interface SessionState {
    /** A kept session is being taken up again. */
    data object Restoring : SessionState

    /** There is a session, but the workspace could not be loaded. [SessionRepository.restore] tries again. */
    data class Stalled(val failure: Failure) : SessionState

    data object SignedOut : SessionState

    /** `workspace` is where the app is, one of the `workspaces` the account belongs to. */
    data class SignedIn(
        val account: Account,
        val workspace: WorkspaceRef,
        val workspaces: List<WorkspaceRef> = listOf(workspace)
    ) : SessionState
}

/** Who is signed in, to which server and workspace. The one place that knows. */
interface SessionRepository {
    val state: StateFlow<SessionState>

    /** The server no longer answers a version of the app this old. */
    val updateRequired: StateFlow<Boolean>

    /** The address of the server signed in to, or empty. */
    val server: String

    /** The workspace the app is in, as web addresses name it; null when signed out. */
    val workspaceSlug: String?
        get() = (state.value as? SessionState.SignedIn)?.workspace?.slug

    /** The code still waited for, so that sign-in reopens where it was left. */
    fun pending(): PendingSignIn?

    /** Take up the kept session, if there is one. */
    suspend fun restore()

    /**
     * Ask the server whether the session still stands and where it leads now. Not being able to
     * ask changes nothing.
     */
    suspend fun check()

    /**
     * Go to another of the account's workspaces. One the phone keeps nothing of needs the server:
     * if it cannot be had, the app stays where it is and the failure is thrown.
     */
    suspend fun switchTo(workspace: String)

    suspend fun options(server: String): SignInOptions
    suspend fun requestCode(server: String, email: String)
    suspend fun verifyCode(server: String, email: String, code: String)

    /** The address a mailed link signs in. */
    suspend fun linkOwner(server: String, token: String): String
    suspend fun followLink(server: String, token: String)

    suspend fun devSignIn(server: String, email: String)

    /** Give up the code waited for. */
    fun forgetPending()

    suspend fun signOut()

    /**
     * The account was deleted: forget its session and everything the phone kept of it, unsent
     * changes included. The server is not asked: it has ended the session already.
     */
    suspend fun forgetDeleted()

    /** What the sign-in screen after a deletion says, once; null otherwise. */
    fun farewell(): String?

    /**
     * The server no longer knows this session (revoked, signed out elsewhere or too old): forget it
     * and everything the phone kept of it, unsent changes included. Not being able to reach the
     * server is not this, and keeps everything.
     */
    suspend fun expired()
}

/** Said on the sign-in screen once the account is deleted. */
const val ACCOUNT_DELETED = "Your account was deleted. What you wrote stays in its workspaces, without your name."

/** How long a first opening waits for a restore key before showing the sign-in screen. */
private const val RESTORE_MILLIS = 10_000L

/** As long as the server accepts a mailed code. */
private const val CODE_SECONDS = 15 * 60

class DefaultSessionRepository(
    private val api: TrackletApi,
    vault: Vault,
    private val places: Places,
    private val restoreKeys: RestoreKeys = NoRestoreKeys,
    /** Where a restore key is made: it outlives the screen that signed in. */
    private val background: CoroutineScope = MainScope(),
    private val nowSeconds: () -> Long = { Clock.System.now().epochSeconds }
) : SessionRepository {
    private val store = SessionStore(vault)
    private val current = MutableStateFlow<SessionState>(
        // With nobody signed in, a phone's first opening may still find the key of the phone before.
        if (store.session == null && !seeking()) SessionState.SignedOut else SessionState.Restoring
    )
    override val state = current.asStateFlow()
    private val restoring = Mutex()
    override val updateRequired = api.updateRequired
    override val server: String get() = store.session?.server.orEmpty().trimEnd('/')

    override fun pending(): PendingSignIn? = store.pending?.takeIf { nowSeconds() - it.askedAtSeconds < CODE_SECONDS }

    override suspend fun restore() = restoring.withLock {
        if (current.value is SessionState.SignedIn) return@withLock
        val kept = store.session?.takeIf { it.secret != forgetting }
        if (kept == null) {
            bringBack()
            return@withLock
        }
        current.value = SessionState.Restoring
        api.connect(kept.server)
        api.resume(kept.secret)
        // What the phone keeps opens at once; the server is asked afterwards.
        if (openKept(kept)) {
            confirm()
            return@withLock
        }
        try {
            load(api.session())
        } catch (failed: TrackletException) {
            stall(failed.failure)
        }
    }

    private fun seeking() = restoreKeys.server != null && !store.restoreSought

    /**
     * Sign in with the key brought from another phone, if there is one. Looked for until there is
     * an answer, then never again: who logs out stays logged out.
     */
    private suspend fun bringBack() {
        val server = restoreKeys.server
        if (current.value != SessionState.Restoring || store.session != null || server == null) return
        try {
            val session = withTimeoutOrNull(RESTORE_MILLIS) {
                api.connect(server)
                val asked = api.restoreQuestion()
                val answer = restoreKeys.answer(asked.options)
                store.restoreSought = answer == null
                answer?.let { api.restoreSignIn(asked.id, it) }
            }
            session?.let { open(server, it) }
        } catch (failed: TrackletException) {
            // A refused key stays refused; an unreachable server is asked at the next opening.
            if (failed.failure is Failure.Refused) store.restoreSought = true
        } finally {
            if (store.session == null) current.value = SessionState.SignedOut
        }
    }

    /** Every sign-in replaces the phone's key: the server ended the old one with its session. */
    private fun makeKey() {
        store.restoreSought = true
        if (restoreKeys.server == null) return
        keying?.cancel()
        keying = background.launch {
            try {
                val asked = api.restoreKeyQuestion()
                restoreKeys.create(asked.options)?.let { api.addRestoreKey(asked.id, it) }
            } catch (_: TrackletException) {
                // Without a key the next phone asks for a sign-in; the next sign-in tries again.
            }
        }
    }

    private var keying: Job? = null

    private suspend fun openKept(kept: StoredSession): Boolean {
        val account = kept.account ?: return false
        val workspace = kept.workspace ?: return false
        val place = places.enter(account.id, workspace.id)
        if (place.store.directory().first() == null) return false
        val all = kept.workspaces.ifEmpty { listOf(workspace) }
        openAll(account.id, all)
        current.value = SessionState.SignedIn(account, workspace, all)
        return true
    }

    private suspend fun openAll(account: String, workspaces: List<WorkspaceRef>) =
        workspaces.forEach { places.open(account, it.id) }

    override suspend fun check() {
        when {
            current.value is SessionState.SignedIn -> restoring.withLock { confirm() }

            store.session != null -> restore()

            // Nobody is signed in: any answer says whether this version is still served.
            updateRequired.value -> try {
                api.signInOptions()
            } catch (_: TrackletException) {
                // Still not answered; what the screen says stays true.
            }
        }
    }

    /** Ask whether the session still stands, and follow what changed about it. */
    private suspend fun confirm() {
        try {
            follow(api.session())
        } catch (failed: TrackletException) {
            if (failed.failure == Failure.SignedOut) expired()
        }
    }

    /** The account may have joined or left workspaces since the app last asked. */
    private suspend fun follow(session: Session) {
        val here = current.value as? SessionState.SignedIn ?: return
        val left = here.workspaces.filter { old -> session.workspaces.none { it.id == old.id } }
        val stays = session.workspaces.firstOrNull { it.id == here.workspace.id }
        if (stays == null) {
            // Removed from where the app is: go to another, if there is one.
            try {
                load(session)
            } catch (failed: TrackletException) {
                places.leave()
                stall(failed.failure)
            }
        } else {
            openAll(session.account.id, session.workspaces)
            keep(session.account, stays, session.workspaces)
        }
        // What belongs to a workspace one has left does not stay on the phone.
        left.forEach { places.erase(here.account.id, it.id) }
    }

    override suspend fun switchTo(workspace: String) = restoring.withLock {
        val here = current.value as? SessionState.SignedIn ?: return@withLock
        val target = here.workspaces.firstOrNull { it.id == workspace } ?: return@withLock
        if (target.id == here.workspace.id) return@withLock
        val place = places.open(here.account.id, target.id)
        if (place.store.directory().first() == null) {
            try {
                place.store.saveDirectory(api.directory(target.id), nowSeconds() * 1000)
            } catch (failed: TrackletException) {
                if (failed.failure == Failure.SignedOut) expired()
                throw failed
            }
        }
        places.enter(here.account.id, target.id)
        keep(here.account, target, here.workspaces)
    }

    private fun keep(account: Account, workspace: WorkspaceRef, all: List<WorkspaceRef>) {
        store.session = store.session?.copy(account = account, workspace = workspace, workspaces = all)
        current.value = SessionState.SignedIn(account, workspace, all)
    }

    override suspend fun options(server: String): SignInOptions {
        api.connect(server)
        return api.signInOptions()
    }

    override suspend fun requestCode(server: String, email: String) {
        api.connect(server)
        api.requestCode(email.trim())
        store.pending = PendingSignIn(server.trim(), email.trim(), nowSeconds())
    }

    override suspend fun verifyCode(server: String, email: String, code: String) {
        api.connect(server)
        open(server, api.verifyCode(email.trim(), code.trim()))
    }

    override suspend fun linkOwner(server: String, token: String): String {
        api.connect(server)
        return api.linkOwner(token)
    }

    override suspend fun followLink(server: String, token: String) {
        api.connect(server)
        open(server, api.followLink(token))
    }

    override suspend fun devSignIn(server: String, email: String) {
        api.connect(server)
        open(server, api.devSignIn(email.trim()))
    }

    override fun forgetPending() {
        store.pending = null
    }

    private var parting: String? = null

    override suspend fun signOut() {
        try {
            api.signOut()
        } catch (failed: TrackletException) {
            // The phone forgets the session whether or not the server could be told.
        }
        expired()
    }

    override suspend fun forgetDeleted() {
        parting = ACCOUNT_DELETED
        expired()
    }

    override fun farewell(): String? = parting.also { parting = null }

    /** The secret of a session whose data is being erased: it is not taken up again meanwhile. */
    private var forgetting: String? = null

    override suspend fun expired() {
        val kept = store.session
        forgetting = kept?.secret
        api.resume(null)
        current.value = SessionState.SignedOut
        // Leaving the place stops the streams and queues, which may be what called this.
        withContext(NonCancellable) {
            // A key still being made must not land after the one cleared here.
            keying?.cancelAndJoin()
            store.restoreSought = true
            restoreKeys.clear()
            places.leave()
            val account = kept?.account
            if (account != null) {
                val all = (kept.workspaces + listOfNotNull(kept.workspace)).map { it.id }.distinct()
                all.forEach { places.erase(account.id, it) }
            }
            // Forgotten last: an app closed halfway finds the session refused again and finishes.
            if (store.session?.secret == kept?.secret) store.session = null
        }
    }

    /** A sign-in succeeded: keep it at once, as the code or link that made it is now used up. */
    private suspend fun open(server: String, session: Session) {
        val workspace = session.workspaces.firstOrNull() ?: throw TrackletException(noWorkspace)
        store.session = api.sessionSecret?.let {
            StoredSession(server.trim(), it, session.account, workspace, session.workspaces)
        }
        store.pending = null
        makeKey()
        try {
            load(session)
        } catch (failed: TrackletException) {
            stall(failed.failure)
        }
    }

    /** Go to the workspace the app was last in, or the first if that one is gone. */
    private suspend fun load(session: Session) {
        val last = store.session?.workspace?.id
        val workspace = session.workspaces.firstOrNull { it.id == last }
            ?: session.workspaces.firstOrNull()
            ?: throw TrackletException(noWorkspace)
        val directory = api.directory(workspace.id)
        val place = places.enter(session.account.id, workspace.id)
        place.store.saveDirectory(directory, nowSeconds() * 1000)
        openAll(session.account.id, session.workspaces)
        keep(session.account, workspace, session.workspaces)
    }

    private suspend fun stall(failure: Failure) {
        if (failure == Failure.SignedOut) expired() else current.value = SessionState.Stalled(failure)
    }

    private val noWorkspace = Failure.Refused("This account belongs to no workspace yet.")
}
