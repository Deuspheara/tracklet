/** What each page of the settings lists. */
package app.tavren.tracklet.feature.settings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.ScreenLoading
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.SlackWords
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.noticeChoices
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
private fun Page(content: LazyListScope.() -> Unit) {
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance()), content = content)
}

private fun LazyListScope.failure(state: SettingsState) {
    val failure = state.failure ?: return
    item(key = "failure") {
        Text(
            failure.message(),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.danger,
            modifier = Modifier.padding(Space.screen)
        )
    }
}

@Composable
private fun Note(words: String) {
    Text(
        words,
        style = Tracklet.type.caption,
        color = Tracklet.colors.textTertiary,
        modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
    )
}

private fun LazyListScope.note(key: String, words: String) {
    item(key = key) { Note(words) }
}

/** What is awaited from the server. */
private fun LazyListScope.waiting(key: String) {
    item(key = key) {
        Box(Modifier.fillMaxWidth().padding(Space.xxl), contentAlignment = Alignment.Center) { ScreenLoading() }
    }
}

@Composable
internal fun MainPage(state: SettingsState, actions: SettingsActions) {
    val signed = state.signed
    Page {
        item(key = "account") {
            Account(signed.name, signed.email, state.me) { actions.go(SettingsPage.Avatar) }
        }
        divider("account")
        item(key = "workspace") {
            val several = signed.workspaces.size > 1
            ValueRow(
                stringResource(R.string.phone_settings_workspace),
                signed.workspace?.name.orEmpty(),
                Trail.Choice.takeIf { several },
                onClick = { actions.pick(SettingsPicker.Workspace) }.takeIf { several }
            )
        }
        divider("workspace")
        item(key = "preferences") { SectionTitle(stringResource(R.string.phone_settings_preferences)) }
        item(key = "notifications") {
            val mailed = when (state.mail?.enabled) {
                true -> stringResource(R.string.phone_settings_emailOn)
                false -> stringResource(R.string.phone_settings_emailOff)
                null -> ""
            }
            ValueRow(
                stringResource(R.string.phone_settings_notifications),
                mailed,
                Trail.Deeper,
                tile = Tile(TrackletIcons.Bell, TileColor.Red)
            ) {
                actions.go(SettingsPage.Notifications)
            }
        }
        state.plan?.let { plan ->
            item(key = "subscription") {
                ValueRow(
                    stringResource(R.string.phone_settings_subscription),
                    plan.tier.label(),
                    Trail.Deeper,
                    tile = Tile(TrackletIcons.Sparkles, TileColor.Green)
                ) {
                    actions.go(SettingsPage.Subscription)
                }
            }
        }
        item(key = "display") {
            ValueRow(
                stringResource(R.string.phone_settings_display),
                state.theme.label(),
                Trail.Choice,
                tile = Tile(TrackletIcons.StatusProgress, TileColor.Indigo)
            ) {
                actions.pick(SettingsPicker.Display)
            }
        }
        item(key = "devices") {
            ValueRow(
                stringResource(R.string.phone_settings_devices),
                "",
                Trail.Deeper,
                tile = Tile(TrackletIcons.Board, TileColor.Blue)
            ) {
                actions.go(SettingsPage.Devices)
            }
        }
        item(key = "blocked") {
            ValueRow(
                stringResource(R.string.phone_blocked_title),
                "",
                Trail.Deeper,
                tile = Tile(TrackletIcons.StatusCanceled, TileColor.Orange)
            ) {
                actions.go(SettingsPage.Blocked)
            }
        }
        divider("devices")
        item(key = "about") { SectionTitle(stringResource(R.string.phone_settings_about)) }
        signed.webAddress?.let { address ->
            item(key = "web") {
                ValueRow(
                    stringResource(R.string.phone_settings_openBrowser),
                    "",
                    Trail.Away,
                    tile = Tile(TrackletIcons.Link, TileColor.Blue)
                ) {
                    actions.browse(address)
                }
            }
        }
        item(key = "support") {
            ValueRow(
                stringResource(R.string.phone_settings_help),
                "",
                Trail.Away,
                tile = Tile(TrackletIcons.Comment, TileColor.Green)
            ) {
                actions.browse(signed.supportAddress)
            }
        }
        item(key = "privacy") {
            ValueRow(
                stringResource(R.string.phone_settings_privacy),
                "",
                Trail.Away,
                tile = Tile(TrackletIcons.File, TileColor.Gray)
            ) {
                actions.browse(signed.privacyAddress)
            }
        }
        item(key = "terms") {
            ValueRow(
                stringResource(R.string.phone_settings_terms),
                "",
                Trail.Away,
                tile = Tile(TrackletIcons.File, TileColor.Gray)
            ) {
                actions.browse(signed.termsAddress)
            }
        }
        item(key = "licences") {
            ValueRow(
                stringResource(R.string.phone_settings_licences),
                "",
                Trail.Deeper,
                tile = Tile(TrackletIcons.Archive, TileColor.Gray)
            ) {
                actions.go(SettingsPage.Licences)
            }
        }
        divider("licences")
        state.crashReports?.let { on ->
            item(key = "crash-reports") { SwitchRow(CrashWords.toggle, "", on, onChange = actions.crashReports) }
            note("crash-reports-note", CrashWords.note)
            divider("crash-reports")
        }
        item(key = "sign-out") {
            val label = if (state.waiting == 0) {
                SharedWords.logOutNow
            } else {
                SharedWords.logOutUnsent(state.waiting)
            }
            DangerRow(label, TrackletIcons.LogOut, actions.signOut)
        }
        item(key = "delete-account") {
            ValueRow(stringResource(R.string.phone_settings_deleteAccount), "", Trail.Deeper) {
                actions.go(SettingsPage.DeleteAccount)
            }
        }
        failure(state)
        item(key = "version") {
            Text(
                "Tracklet ${signed.version}\n${signed.server.substringAfter("://")}",
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(Space.xxl)
            )
        }
    }
}

/** What this phone is told at once, on a server that pushes. */
private fun LazyListScope.phone(state: SettingsState, actions: SettingsActions) {
    if (state.push == PushStatus.Unavailable) return
    item(key = "phone") { Note(stringResource(R.string.phone_settings_onPhone)) }
    when (state.push) {
        PushStatus.Unasked -> item(key = "push-off") {
            ValueRow(
                stringResource(R.string.phone_settings_push),
                stringResource(R.string.phone_settings_turnOn),
                Trail.Deeper,
                onClick = actions.turnOnPush
            )
        }

        PushStatus.Denied -> item(key = "denied") { Note(stringResource(R.string.phone_settings_pushDenied)) }

        else -> {
            val pushed = state.pushed
            if (pushed == null) {
                waiting("push-loading")
            } else {
                items(noticeChoices, key = { "push-${it.kind.name}" }) { choice ->
                    SwitchRow(choice.title, "", pushed.pushes(choice.kind)) {
                        actions.pushed(pushed.toggled(choice.kind))
                    }
                }
            }
        }
    }
    divider("phone")
}

/** What reaches the person in Slack, once Slack is connected to the workspace. */
private fun LazyListScope.slack(state: SettingsState, actions: SettingsActions) {
    val pushed = state.pushed ?: return
    val slack = pushed.slack ?: return
    note("slack", SlackWords.TITLE)
    if (slack.linked) {
        item(key = "slack-on") {
            SwitchRow(SlackWords.toggle, SlackWords.linked(slack.account), slack.on) {
                actions.pushed(pushed.copy(slack = slack.switched()))
            }
        }
    } else {
        note("slack-unlinked", SlackWords.unlinked)
    }
    divider("slack")
}

/** The mail choices are the web's: what arrives in the inbox that is also mailed. */
@Composable
internal fun NotificationsPage(state: SettingsState, actions: SettingsActions) {
    Page {
        phone(state, actions)
        slack(state, actions)
        val mail = state.mail
        if (mail == null) {
            val failure = state.failure
            if (failure == null) waiting("loading") else note("loading", failure.message())
            return@Page
        }
        if (state.push != PushStatus.Unavailable) {
            item(key = "by-mail") { Note(stringResource(R.string.phone_settings_byEmail)) }
        }
        item(key = "intro") { Note(stringResource(R.string.phone_settings_mailIntro)) }
        item(key = "enabled") {
            SwitchRow(stringResource(R.string.phone_settings_mail), state.signed.email, mail.enabled) {
                actions.mail(mail.copy(enabled = it))
            }
        }
        item(key = "digest") {
            SwitchRow(
                stringResource(R.string.phone_settings_digest),
                stringResource(R.string.phone_settings_digestDetail),
                mail.digest,
                enabled = mail.enabled
            ) { actions.mail(mail.copy(digest = it)) }
        }
        divider("digest")
        item(key = "kinds") { Note(stringResource(R.string.phone_settings_kinds)) }
        items(noticeChoices, key = { it.kind.name }) { (kind, title, detail) ->
            SwitchRow(title, detail, mail.mails(kind), enabled = mail.enabled) { actions.mail(mail.toggled(kind)) }
        }
        failure(state)
    }
}

@Composable
internal fun DevicesPage(state: SettingsState, actions: SettingsActions) {
    val now = LocalWallClock.current.now()
    Page {
        val devices = state.devices
        if (devices == null) {
            val failure = state.failure
            if (failure == null) waiting("loading") else note("loading", failure.message())
            if (state.failure != null) {
                item(key = "again") {
                    WordButton(stringResource(R.string.phone_settings_tryAgain), actions.loadDevices)
                }
            }
            return@Page
        }
        items(devices, key = { it.id }) { device -> DeviceRow(device, now) { actions.signOutDevice(device) } }
        failure(state)
    }
}

@Composable
internal fun BlockedPage(state: SettingsState, actions: SettingsActions) {
    val empty = stringResource(R.string.phone_blocked_empty)
    val unblock = stringResource(R.string.phone_blocked_unblock)
    Page {
        val blocked = state.blocked
        if (blocked == null) {
            val failure = state.failure
            if (failure == null) waiting("loading") else note("loading", failure.message())
            if (state.failure != null) {
                item(key = "again") {
                    WordButton(stringResource(R.string.phone_settings_tryAgain), actions.loadBlocked)
                }
            }
            return@Page
        }
        if (blocked.isEmpty()) note("none", empty)
        items(blocked, key = { it.id }) { person -> BlockedRow(person, unblock) { actions.unblock(person) } }
        failure(state)
    }
}

/** The list a build writes among the app's assets (`apps/mobile/licences/README.md`). */
private const val LICENCES = "licences.json"

/** What the app is built with, and under which terms. */
@Composable
internal fun LicencesPage(state: SettingsState, actions: SettingsActions) {
    val assets = LocalContext.current.assets
    LaunchedEffect(assets) {
        val list = withContext(Dispatchers.IO) {
            runCatching { assets.open(LICENCES).bufferedReader().use { it.readText() } }.getOrNull()
        }
        list?.let(actions.licencesRead)
    }
    Page {
        items(state.licences.libraries) { library ->
            TwoLineRow(library.name, library.licence) { actions.read(library) }
        }
    }
}

/** One licence, whole, with what it covers. */
@Composable
internal fun LicencePage(state: SettingsState) {
    val library = state.licence ?: return
    Page {
        note(
            "licence",
            listOf(library.licence, library.parts.joinToString()).filter {
                it.isNotEmpty()
            }.joinToString("\n")
        )
        // A paragraph at a time: some of these run to many screens.
        items(state.licences.textOf(library).split("\n\n")) { paragraph ->
            Text(
                paragraph,
                style = Tracklet.type.caption,
                color = Tracklet.colors.text,
                modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.xs)
            )
        }
    }
}
