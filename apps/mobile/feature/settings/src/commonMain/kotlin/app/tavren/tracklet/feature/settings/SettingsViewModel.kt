package app.tavren.tracklet.feature.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.SettingsRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.ShippedLibrary
import app.tavren.tracklet.model.ShippedLicences
import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.WorkspaceRef
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The pages of the settings. */
enum class SettingsPage(val title: String) {
    Main("Settings"),
    Notifications("Notifications"),
    Devices("Signed-in devices"),
    Licences("Licences"),

    /** One of them, whole; headed by its own name. */
    Licence("Licence")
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

    /** The server's privacy policy and help page, which say so themselves when unpublished. */
    val privacyAddress: String get() = "$server/privacy"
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
    /** Null while they have not been received. */
    val devices: List<Device>? = null,
    /** Changes not sent yet, which signing out loses. */
    val waiting: Int = 0,
    val failure: Failure? = null,
    /** What the app ships with, once its list has been read. */
    val licences: ShippedLicences = ShippedLicences(),
    /** The one being read. */
    val licence: ShippedLibrary? = null
)

private data class Looking(
    val page: SettingsPage = SettingsPage.Main,
    val picker: SettingsPicker? = null,
    val devices: List<Device>? = null,
    val pushed: PushPrefs? = null,
    val failure: Failure? = null,
    val licences: ShippedLicences = ShippedLicences(),
    val licence: ShippedLibrary? = null
)

class SettingsViewModel(
    private val session: SessionRepository,
    private val settings: SettingsRepository,
    private val appearance: Appearance,
    private val push: PushRepository,
    sync: Sync,
    private val app: AppInfo
) : ViewModel() {
    private val looking = MutableStateFlow(Looking())

    private val kept = combine(appearance.theme, settings.mail, sync.waiting, ::Triple)

    val state = combine(session.state, kept, looking, push.status) { here, (theme, mail, waiting), seen, status ->
        SettingsState(
            push = status,
            pushed = seen.pushed,
            signed = signed(here),
            page = seen.page,
            picker = seen.picker,
            theme = theme,
            mail = mail,
            devices = seen.devices,
            waiting = waiting,
            failure = seen.failure,
            licences = seen.licences,
            licence = seen.licence
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), SettingsState())

    private fun signed(here: SessionState): Signed {
        val account = (here as? SessionState.SignedIn) ?: return Signed(version = app.version)
        return Signed(
            account.account.name,
            account.account.email,
            account.workspace,
            account.workspaces,
            session.server,
            app.version
        )
    }

    /** The settings are in front: how mail is sent says itself on their first page. */
    fun shown() {
        ask { settings.refreshMail() }
    }

    fun go(page: SettingsPage) {
        looking.update { it.copy(page = page, picker = null, failure = null) }
        if (page == SettingsPage.Devices) loadDevices()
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

    fun signOut() {
        viewModelScope.launch { session.signOut() }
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
