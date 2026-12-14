package app.tavren.tracklet.feature.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.data.CrashSwitch
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.ModerationRepository
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.SettingsRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.DeletionAnswer
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.ShippedLibrary
import app.tavren.tracklet.model.ShippedLicences
import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.presentation.SharedWords
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The pages of the settings. */
enum class SettingsPage {
    Main,
    Notifications,
    Subscription,
    Avatar,
    Devices,
    Blocked,
    Licences,

    /** One of them, whole; headed by its own name. */
    Licence,

    DeleteAccount;

    val title: String
        get() = when (this) {
            Main -> SharedWords.pageSettings
            Notifications -> SharedWords.pageNotifications
            Subscription -> SharedWords.pageSubscription
            Avatar -> SharedWords.pageAvatar
            Devices -> SharedWords.pageDevices
            Blocked -> SharedWords.pageBlocked
            Licences -> SharedWords.pageLicences
            Licence -> SharedWords.pageLicence
            DeleteAccount -> SharedWords.pageDeleteAccount
        }
}

/** The choices made from a card. */
enum class SettingsPicker { Workspace, Display }

/** Who is signed in, where, and with which app. */
data class Signed(
    val name: String = "",
    val email: String = "",
    val workspace: WorkspaceRef? = null,
    val workspaces: List<WorkspaceRef> = emptyList(),
    val server: String = "",
    val version: String = ""
) {
    /** Where the browser shows this workspace. */
    val webAddress: String? get() = workspace?.let { "$server/app/${it.slug}" }

    /** The server's privacy policy, terms and help page, which say so themselves when unpublished. */
    val privacyAddress: String get() = "$server/privacy"
    val termsAddress: String get() = "$server/terms"
    val supportAddress: String get() = "$server/support"
}

data class SettingsState(
    val signed: Signed = Signed(),
    val page: SettingsPage = SettingsPage.Main,
    val picker: SettingsPicker? = null,
    val theme: ThemeChoice = ThemeChoice.System,
    /** Null until received. */
    val mail: MailPrefs? = null,
    val push: PushStatus = PushStatus.Unavailable,
    /** Null until received. */
    val pushed: PushPrefs? = null,
    /** Null until received, and on a server that limits nothing: then there is no such page. */
    val plan: AccountPlan? = null,
    /** Null while they have not been received. */
    val devices: List<Device>? = null,
    /** Null while they have not been received. */
    val blocked: List<BlockedPerson>? = null,
    /** Changes not sent yet, which signing out loses. */
    val waiting: Int = 0,
    val failure: Failure? = null,
    /** What the app ships with, once its list has been read. */
    val licences: ShippedLicences = ShippedLicences(),
    /** The one being read. */
    val licence: ShippedLibrary? = null,
    val deletion: Deletion = Deletion(),
    /** The signed-in person as the workspace draws them, once the names are in. */
    val me: Person? = null,
    /** The crash reports' switch, or null in a build that has nowhere to send them. */
    val crashReports: Boolean? = null
)

/** Where deleting the account stands, on its page. */
data class Deletion(
    /** Null until the server has said what deleting would do. */
    val preview: DeletionPreview? = null,
    /** The workspaces ticked to go with the account: all those it is the only member of. */
    val ticked: Set<String> = emptySet(),
    val codeSent: Boolean = false,
    val code: String = "",
    val busy: Boolean = false,
    /** Why the server last said no; the preview is then its newest. */
    val refusal: DeletionRefusal? = null
) {
    /** Something the person must do elsewhere first, or that the server cannot do yet. */
    val blocked: Boolean get() = preview == null || preview.handovers.isNotEmpty() || preview.loneUnsupported

    val allTicked: Boolean get() = preview?.lone?.all { it.id in ticked } ?: false

    val canSendCode: Boolean get() = !blocked && allTicked && !busy
    val canDelete: Boolean get() = codeSent && canSendCode && code.length == DELETION_CODE_DIGITS
}

/** The server mails six digits to a phone. */
const val DELETION_CODE_DIGITS = 6

/** What the phone keeps and the settings show. */
private data class Kept(val theme: ThemeChoice, val mail: MailPrefs?, val waiting: Int, val crashReports: Boolean?)

private data class Looking(
    val page: SettingsPage = SettingsPage.Main,
    val picker: SettingsPicker? = null,
    val plan: AccountPlan? = null,
    val devices: List<Device>? = null,
    val blocked: List<BlockedPerson>? = null,
    val pushed: PushPrefs? = null,
    val failure: Failure? = null,
    val licences: ShippedLicences = ShippedLicences(),
    val licence: ShippedLibrary? = null,
    val deletion: Deletion = Deletion()
)

// The settings' every action: they share its state, so they are one class.
@Suppress("TooManyFunctions", "LongParameterList")
class SettingsViewModel(
    private val session: SessionRepository,
    private val settings: SettingsRepository,
    private val appearance: Appearance,
    private val push: PushRepository,
    sync: Sync,
    private val app: AppInfo,
    private val crashes: CrashSwitch,
    private val directory: DirectoryRepository,
    private val moderation: ModerationRepository
) : ViewModel() {
    private val looking = MutableStateFlow(Looking())

    private val kept =
        combine(appearance.theme, settings.mail, sync.waiting, crashes.on) { theme, mail, waiting, crash ->
            Kept(theme, mail, waiting, crash.takeIf { crashes.offered })
        }

    val state = combine(session.state, kept, looking, push.status, directory.directory) {
            here,
            phone,
            seen,
            status,
            names
        ->
        SettingsState(
            crashReports = phone.crashReports,
            push = status,
            pushed = seen.pushed,
            signed = signed(here, session.server, app.version),
            page = seen.page,
            picker = seen.picker,
            theme = phone.theme,
            mail = phone.mail,
            plan = seen.plan,
            devices = seen.devices,
            blocked = seen.blocked,
            waiting = phone.waiting,
            failure = seen.failure,
            licences = seen.licences,
            licence = seen.licence,
            deletion = seen.deletion,
            me = names?.let { found -> found.people.firstOrNull { it.id == found.myId } }
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), SettingsState())

    /** The settings are in front: how mail is sent says itself on their first page. */
    fun shown() {
        ask { settings.refreshMail() }
        loadPlan()
    }

    fun go(page: SettingsPage) {
        looking.update { it.copy(page = page, picker = null, failure = null) }
        if (page == SettingsPage.Subscription) loadPlan()
        if (page == SettingsPage.Devices) loadDevices()
        if (page == SettingsPage.Blocked) loadBlocked()
        if (page == SettingsPage.DeleteAccount) {
            // Each visit starts again from what the server says now.
            looking.update { it.copy(deletion = Deletion()) }
            loadDeletion()
        }
        if (page == SettingsPage.Notifications) {
            shown()
            loadPush()
        }
    }

    /**
     * The list the build put in the app, which only the platform can open. One that cannot be
     * read is the build's fault and shows as no list.
     */
    fun licencesRead(json: String) {
        val read = runCatching { ShippedLicences.read(json) }.getOrNull() ?: return
        looking.update { it.copy(licences = read) }
    }

    fun read(library: ShippedLibrary) {
        looking.update { it.copy(licence = library) }
        go(SettingsPage.Licence)
    }

    fun pick(picker: SettingsPicker?) = looking.update { it.copy(picker = picker) }

    fun crashReports(on: Boolean) = crashes.set(on)

    fun display(theme: ThemeChoice) {
        pick(null)
        appearance.choose(theme)
    }

    fun switchTo(workspace: WorkspaceRef) {
        pick(null)
        ask { session.switchTo(workspace.id) }
    }

    fun mail(prefs: MailPrefs) {
        viewModelScope.launch { settings.setMail(prefs) }
    }

    /** The character and face worn from now on, null for the default; with `color`, that one too. */
    fun avatar(look: AvatarLook?, color: String? = null) = ask {
        if (color == null) directory.setAvatar(look) else directory.setColor(color)
    }

    fun turnOnPush() = push.ask()

    /** Chosen at once on screen, and put back if the server would not have it. */
    fun pushed(prefs: PushPrefs) {
        val before = looking.value.pushed
        looking.update { it.copy(pushed = prefs, failure = null) }
        viewModelScope.launch {
            try {
                push.setPrefs(prefs)
            } catch (failed: TrackletException) {
                looking.update { it.copy(pushed = before, failure = failed.failure) }
            }
        }
    }

    private fun loadPlan() {
        viewModelScope.launch {
            // A server without plans, or out of reach, leaves what was last heard.
            try {
                val plan = settings.accountPlan()
                looking.update { it.copy(plan = plan) }
            } catch (_: TrackletException) {
                return@launch
            }
        }
    }

    private fun loadPush() {
        viewModelScope.launch {
            // Of no use to say that a server without push has no preferences.
            val prefs = try {
                push.prefs()
            } catch (_: TrackletException) {
                null
            }
            if (prefs != null) looking.update { it.copy(pushed = prefs) }
        }
    }

    fun loadDevices() = ask {
        val devices = settings.devices()
        looking.update { it.copy(devices = devices) }
    }

    fun signOutDevice(device: Device) = ask {
        settings.signOutDevice(device.id)
        looking.update { seen -> seen.copy(devices = seen.devices?.filterNot { it.id == device.id }) }
    }

    fun loadBlocked() = ask {
        val blocked = moderation.blocked()
        looking.update { it.copy(blocked = blocked) }
    }

    fun unblock(person: BlockedPerson) = ask {
        moderation.setBlocked(person.id, false)
        looking.update { seen -> seen.copy(blocked = seen.blocked?.filterNot { it.id == person.id }) }
    }

    fun signOut() {
        viewModelScope.launch { session.signOut() }
    }

    fun loadDeletion() = ask {
        val preview = settings.deletionPreview()
        deleting {
            it.copy(preview = preview, ticked = it.ticked.filterTo(mutableSetOf()) { id -> id in preview.loneIds })
        }
    }

    /** A workspace that goes with the account, ticked or unticked. */
    fun tick(workspace: String) = deleting {
        it.copy(ticked = if (workspace in it.ticked) it.ticked - workspace else it.ticked + workspace)
    }

    fun sendDeletionCode() {
        if (!looking.value.deletion.canSendCode) return
        busy {
            settings.requestDeletionCode()
            deleting { it.copy(codeSent = true) }
        }
    }

    /** Only digits, as many as the server mails. */
    fun deletionCode(typed: String) = deleting {
        it.copy(code = typed.filter(Char::isDigit).take(DELETION_CODE_DIGITS))
    }

    fun deleteAccount() {
        val asked = looking.value.deletion
        if (!asked.canDelete) return
        busy {
            when (val answer = settings.deleteAccount(asked.code, asked.ticked.toList())) {
                // Everything the phone kept of the account goes, and the settings with it.
                DeletionAnswer.Deleted -> session.forgetDeleted()

                // Nothing was deleted and the code still holds: say why, with what holds now.
                is DeletionAnswer.Refused -> deleting {
                    it.copy(
                        preview = answer.preview,
                        refusal = answer.reason,
                        ticked = it.ticked.filterTo(mutableSetOf()) { id -> id in answer.preview.loneIds }
                    )
                }
            }
        }
    }

    private fun deleting(change: (Deletion) -> Deletion) = looking.update { it.copy(deletion = change(it.deletion)) }

    /** One request of the deletion at a time; its failure is said on the page. */
    private fun busy(request: suspend () -> Unit) {
        looking.update { it.copy(failure = null, deletion = it.deletion.copy(busy = true, refusal = null)) }
        viewModelScope.launch {
            try {
                request()
            } catch (failed: TrackletException) {
                looking.update { it.copy(failure = failed.failure) }
            } finally {
                deleting { it.copy(busy = false) }
            }
        }
    }

    private fun ask(request: suspend () -> Unit) {
        looking.update { it.copy(failure = null) }
        viewModelScope.launch {
            try {
                request()
            } catch (failed: TrackletException) {
                looking.update { it.copy(failure = failed.failure) }
            }
        }
    }
}

private val DeletionPreview.loneIds: Set<String> get() = lone.mapTo(mutableSetOf()) { it.id }

/** Who is signed in to `server`, and the app's `version`. */
private fun signed(here: SessionState, server: String, version: String): Signed {
    val account = (here as? SessionState.SignedIn) ?: return Signed(version = version)
    return Signed(account.account.name, account.account.email, account.workspace, account.workspaces, server, version)
}
