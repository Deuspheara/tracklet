package app.tavren.tracklet.feature.settings

import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.backShrinks
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.pageBack
import app.tavren.tracklet.designsystem.pageForward
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.ShippedLibrary
import app.tavren.tracklet.model.ThemeChoice
import app.tavren.tracklet.model.WorkspaceRef
import org.koin.compose.viewmodel.koinViewModel

/** Everything the settings can ask for. */
internal data class SettingsActions(
    val close: () -> Unit = {},
    val go: (SettingsPage) -> Unit = {},
    val pick: (SettingsPicker?) -> Unit = {},
    val display: (ThemeChoice) -> Unit = {},
    val switchTo: (WorkspaceRef) -> Unit = {},
    val mail: (MailPrefs) -> Unit = {},
    val turnOnPush: () -> Unit = {},
    val pushed: (PushPrefs) -> Unit = {},
    val loadDevices: () -> Unit = {},
    val signOutDevice: (Device) -> Unit = {},
    val loadBlocked: () -> Unit = {},
    val unblock: (BlockedPerson) -> Unit = {},
    val browse: (String) -> Unit = {},
    val licencesRead: (String) -> Unit = {},
    val read: (ShippedLibrary) -> Unit = {},
    val signOut: () -> Unit = {},
    val loadDeletion: () -> Unit = {},
    val tick: (String) -> Unit = {},
    val sendDeletionCode: () -> Unit = {},
    val deletionCode: (String) -> Unit = {},
    val deleteAccount: () -> Unit = {},
    val crashReports: (Boolean) -> Unit = {},
    val avatar: (AvatarLook?, String?) -> Unit = { _, _ -> }
)

/** The settings, in the platform's own container. `underStatusBar` as that container needs. */
@Composable
fun SettingsScreen(onClose: () -> Unit, underStatusBar: Boolean = true, model: SettingsViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val browser = LocalUriHandler.current
    LaunchedEffect(model) { model.shown() }
    val close = {
        // Opened again, they open at their start.
        model.go(SettingsPage.Main)
        onClose()
    }
    val back = backShrinks {
        if (state.page == SettingsPage.Main) close() else model.go(state.page.before)
    }
    SettingsContent(
        state,
        SettingsActions(
            close = close,
            go = model::go,
            pick = model::pick,
            display = model::display,
            switchTo = model::switchTo,
            mail = model::mail,
            turnOnPush = model::turnOnPush,
            pushed = model::pushed,
            loadDevices = { model.loadDevices() },
            signOutDevice = model::signOutDevice,
            loadBlocked = { model.loadBlocked() },
            unblock = { model.unblock(it) },
            browse = browser::openUri,
            licencesRead = model::licencesRead,
            read = model::read,
            signOut = model::signOut,
            loadDeletion = { model.loadDeletion() },
            tick = { model.tick(it) },
            sendDeletionCode = model::sendDeletionCode,
            deletionCode = { model.deletionCode(it) },
            deleteAccount = model::deleteAccount,
            crashReports = model::crashReports,
            avatar = model::avatar
        ),
        underStatusBar,
        back
    )
}

@Composable
internal fun SettingsContent(
    state: SettingsState,
    actions: SettingsActions,
    underStatusBar: Boolean = true,
    /** What moves with the way back. */
    back: Modifier = Modifier
) {
    Box(back.fillMaxSize()) {
        Screen(underStatusBar = underStatusBar) {
            Column(Modifier.fillMaxSize()) {
                Header(state, actions)
                AnimatedContent(
                    targetState = state.page,
                    transitionSpec = { if (targetState > initialState) pageForward() else pageBack() },
                    label = "settings page"
                ) { page ->
                    when (page) {
                        SettingsPage.Main -> MainPage(state, actions)
                        SettingsPage.Notifications -> NotificationsPage(state, actions)
                        SettingsPage.Subscription -> SubscriptionPage(state)
                        SettingsPage.Avatar -> AvatarPage(state, actions)
                        SettingsPage.Devices -> DevicesPage(state, actions)
                        SettingsPage.Blocked -> BlockedPage(state, actions)
                        SettingsPage.Licences -> LicencesPage(state, actions)
                        SettingsPage.Licence -> LicencePage(state)
                        SettingsPage.DeleteAccount -> DeletePage(state, actions)
                    }
                }
            }
        }
        state.picker?.let { Picker(it, state, actions) }
    }
}

@Composable
private fun Header(state: SettingsState, actions: SettingsActions) {
    val page = state.page
    Box(
        Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(horizontal = Space.lg),
        contentAlignment = Alignment.CenterStart
    ) {
        if (page == SettingsPage.Main) {
            CircleButton(TrackletIcons.Close, stringResource(R.string.phone_settings_close), actions.close)
        } else {
            CircleButton(TrackletIcons.Back, stringResource(R.string.phone_settings_back), { actions.go(page.before) })
        }
        Text(
            when (page) {
                SettingsPage.Licence -> state.licence?.name ?: page.title
                else -> page.title
            },
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            // Clear of the button on the left, and so centred.
            modifier = Modifier.align(Alignment.Center).padding(horizontal = 56.dp).semantics { heading() }
        )
    }
}

/** The page the way back leads to. */
private val SettingsPage.before: SettingsPage
    get() = if (this == SettingsPage.Licence) SettingsPage.Licences else SettingsPage.Main

@Composable
internal fun ThemeChoice.label(): String = stringResource(
    when (this) {
        ThemeChoice.System -> R.string.phone_settings_themeAuto
        ThemeChoice.Light -> R.string.phone_settings_themeLight
        ThemeChoice.Dark -> R.string.phone_settings_themeDark
    }
)

@Composable
private fun Picker(picker: SettingsPicker, state: SettingsState, actions: SettingsActions) {
    val title = if (picker == SettingsPicker.Display) {
        stringResource(R.string.phone_settings_display)
    } else {
        stringResource(R.string.phone_settings_workspace)
    }
    PickerCard(title, { actions.pick(null) }) {
        when (picker) {
            SettingsPicker.Display -> items(ThemeChoice.entries, key = { it.name }) { theme ->
                PickerRow(theme.label(), theme == state.theme, { actions.display(theme) })
            }

            SettingsPicker.Workspace -> items(state.signed.workspaces, key = { it.id }) { workspace ->
                val here = workspace.id == state.signed.workspace?.id
                PickerRow(workspace.name, here, { actions.switchTo(workspace) })
            }
        }
    }
}
