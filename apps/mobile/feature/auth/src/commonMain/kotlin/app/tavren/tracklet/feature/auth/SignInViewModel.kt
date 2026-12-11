package app.tavren.tracklet.feature.auth

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class SignInStep { Welcome, Email, Code }

/** A link nobody asked for on this phone, waiting for a yes. */
data class LinkConfirmation(val server: String, val email: String, val token: String) {
    val termsAddress: String get() = termsOf(server)
}

data class SignInState(
    val server: String = "",
    val email: String = "",
    val code: String = "",
    val step: SignInStep = SignInStep.Welcome,
    val busy: Boolean = false,
    val failure: Failure? = null,
    /** The server is a development one that signs in without a code. */
    val devSignIn: Boolean = false,
    /** The server mails six digits; one that does not mails letters too. */
    val digitCodes: Boolean = true,
    /** Seconds until another code may be asked for. */
    val resendIn: Int = 0,
    val changingServer: Boolean = false,
    val confirm: LinkConfirmation? = null,
    /** What happened before sign-in was shown, such as the account being deleted. */
    val notice: String? = null
) {
    val canContinue: Boolean
        get() = when (step) {
            SignInStep.Welcome -> true
            SignInStep.Email -> server.isNotBlank() && "@" in email
            SignInStep.Code -> if (digitCodes) code.length == CODE_DIGITS else code.isNotBlank()
        }

    /** The terms of use of the server being signed in to. */
    val termsAddress: String get() = termsOf(server)
}

/** Where `server`'s terms of use are read; one typed without a scheme is reached over HTTPS. */
private fun termsOf(server: String): String =
    server.trim().trimEnd('/').let { if ("://" in it) it else "https://$it" } + "/terms"

sealed interface SignInEvent {
    data class ServerChanged(val value: String) : SignInEvent
    data class EmailChanged(val value: String) : SignInEvent
    data class CodeChanged(val value: String) : SignInEvent

    /** The main button of a step. */
    data object Continue : SignInEvent
    data object SignInWithoutCode : SignInEvent
    data object ChangeServer : SignInEvent
    data object Resend : SignInEvent
    data object Back : SignInEvent
    data object ConfirmLink : SignInEvent
}

internal const val CODE_DIGITS = 6
internal const val RESEND_SECONDS = 30

class SignInViewModel(private val session: SessionRepository, private val links: LinkInbox) : ViewModel() {
    private val current = MutableStateFlow(SignInState())
    val state = current.asStateFlow()
    private var countdown: Job? = null

    /** The server offered first. A code still waited for reopens where it was left. */
    fun start(server: String) {
        if (current.value.server.isNotEmpty()) return
        val waiting = session.pending()
        val notice = session.farewell()
        current.update {
            if (waiting == null) {
                it.copy(server = server, notice = notice)
            } else {
                it.copy(server = waiting.server, email = waiting.email, step = SignInStep.Code, notice = notice)
            }
        }
        askOptions()
        viewModelScope.launch {
            links.link.filterIsInstance<AppLink.SignIn>().collect { link ->
                // One thing at a time: a link that arrives during a request waits for its end.
                current.first { !it.busy }
                links.done(link)
                answer(link)
            }
        }
    }

    fun on(event: SignInEvent) {
        when (event) {
            is SignInEvent.ServerChanged ->
                current.update { it.copy(server = event.value, failure = null, devSignIn = false) }

            is SignInEvent.EmailChanged -> {
                current.update { it.copy(email = event.value, failure = null) }
                if (!current.value.devSignIn) askOptions()
            }

            is SignInEvent.CodeChanged -> typed(event.value)

            SignInEvent.Continue -> proceed()

            SignInEvent.SignInWithoutCode -> run { session.devSignIn(it.server, it.email) }

            SignInEvent.ChangeServer -> current.update { it.copy(changingServer = true) }

            SignInEvent.Resend -> if (current.value.resendIn == 0) askForCode()

            SignInEvent.Back -> back()

            SignInEvent.ConfirmLink -> current.value.confirm?.let { asked ->
                run {
                    session.followLink(asked.server, asked.token)
                    current.update { state -> state.copy(confirm = null) }
                }
            }
        }
    }

    private fun typed(code: String) {
        if (current.value.busy) return
        current.update { it.copy(code = code, failure = null) }
        // The last digit is the answer: there is nothing left to decide.
        if (current.value.digitCodes && code.length == CODE_DIGITS) proceed()
    }

    private fun proceed() {
        if (!current.value.canContinue) return
        when (current.value.step) {
            SignInStep.Welcome -> current.update { it.copy(step = SignInStep.Email) }

            SignInStep.Email -> askForCode()

            SignInStep.Code -> run(onRefused = { it.copy(code = "") }) {
                session.verifyCode(it.server, it.email, it.code)
            }
        }
    }

    private fun askForCode() = run {
        // What the server mails decides which field follows.
        val options = optionsOf(it.server)
        session.requestCode(it.server, it.email)
        current.update { state ->
            state.copy(step = SignInStep.Code, code = "", digitCodes = options.digitCodes)
        }
        countDown()
    }

    private fun back() {
        val state = current.value
        if (state.busy) return
        if (state.confirm != null) {
            current.update { it.copy(confirm = null, failure = null) }
            return
        }
        if (state.step == SignInStep.Code) {
            session.forgetPending()
            countdown?.cancel()
        }
        current.update {
            val before = if (it.step == SignInStep.Code) SignInStep.Email else SignInStep.Welcome
            it.copy(step = before, code = "", failure = null, resendIn = 0, changingServer = false)
        }
    }

    /**
     * A mailed link was opened. It signs in at once only when this phone asked for it; any other
     * is confirmed first, so that nobody can sign someone into an account of their choosing.
     */
    private fun answer(link: AppLink.SignIn) {
        val waiting = session.pending()
        val server = waiting?.server ?: current.value.server
        val origin = link.origin
        if (origin != null && !sameOrigin(origin, server)) {
            current.update { it.copy(failure = Failure.Refused(SharedWords.failureOtherServer)) }
            return
        }
        val expected = waiting?.email ?: current.value.email.takeIf { current.value.step == SignInStep.Code }
        run {
            val owner = session.linkOwner(server, link.token)
            if (expected != null && owner.equals(expected.trim(), ignoreCase = true)) {
                current.update {
                    it.copy(
                        server = server,
                        email = expected,
                        step = SignInStep.Code,
                        code = link.code.orEmpty(),
                        confirm = null
                    )
                }
                session.followLink(server, link.token)
            } else {
                current.update { it.copy(confirm = LinkConfirmation(server, owner, link.token)) }
            }
        }
    }

    private fun countDown() {
        countdown?.cancel()
        countdown = viewModelScope.launch {
            for (left in RESEND_SECONDS downTo 0) {
                current.update { it.copy(resendIn = left) }
                if (left > 0) delay(1_000)
            }
        }
    }

    private var asking = false
    private var answered: Pair<String, SignInOptions>? = null

    /** How `server` signs people in, asked once for each server. */
    private suspend fun optionsOf(server: String): SignInOptions = answered?.takeIf { it.first == server }?.second
        ?: session.options(server).also { answered = server to it }

    private fun askOptions() {
        val server = current.value.server
        if (asking || server.isBlank()) return
        asking = true
        viewModelScope.launch {
            try {
                val options = optionsOf(server)
                current.update {
                    if (it.server != server) {
                        it
                    } else {
                        it.copy(devSignIn = options.devSignIn, digitCodes = options.digitCodes)
                    }
                }
            } catch (_: TrackletException) {
                // Only shapes the form; signing in says why the server cannot be reached.
            } finally {
                asking = false
            }
        }
    }

    private fun run(onRefused: (SignInState) -> SignInState = { it }, action: suspend (SignInState) -> Unit) {
        if (current.value.busy) return
        current.update { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            try {
                action(current.value)
            } catch (failed: TrackletException) {
                val refused = failed.failure is Failure.Refused
                current.update { (if (refused) onRefused(it) else it).copy(failure = failed.failure) }
            } finally {
                current.update { it.copy(busy = false) }
            }
        }
    }
}

/** Whether two addresses name the same scheme, host and port. */
internal fun sameOrigin(a: String, b: String): Boolean {
    fun origin(address: String): String {
        val scheme = address.trim().substringBefore("://", "https").lowercase()
        val host = address.trim().substringAfter("://").substringBefore('/').lowercase()
        return "$scheme://$host"
    }
    return origin(a) == origin(b)
}
