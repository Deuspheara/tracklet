package app.tavren.tracklet.feature.settings

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Fate
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.ShippedLibrary
import app.tavren.tracklet.model.ShippedLicences
import app.tavren.tracklet.model.WorkspaceFate
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.datetime.TimeZone
import org.robolectric.RuntimeEnvironment

private const val NOW = 10_800_000L

class SettingsScreenshotTest : ScreenshotSuite() {
    private val signed = Signed(
        "Ada Moreau",
        "ada@demo.test",
        here,
        listOf(here, WorkspaceRef("s", "Side project", "side")),
        "https://tracklet.example",
        "1.0.0"
    )

    private val ada = Person("me", "Ada Moreau", "#dd3c8c", isAgent = false, look = AvatarLook("peach", "happy"))

    private val main = SettingsState(signed, mail = MailPrefs(enabled = true), me = ada)

    private fun capture(name: String, state: SettingsState, dark: Boolean = false) = screenshot("settings-$name") {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC })) {
                SettingsContent(state, SettingsActions())
            }
        }
    }

    @Test
    fun main() = capture("main", main)

    @Test
    fun mainDark() = capture("main-dark", main, dark = true)

    @Test
    fun avatar() = capture("avatar", main.copy(page = SettingsPage.Avatar))

    @Test
    fun unsent() = capture("unsent", main.copy(waiting = 3))

    /** In a build that sends crash reports: the switch, and what it sends. */
    @Test
    fun crashReports() = capture("crash-reports", main.copy(crashReports = true))

    @Test
    fun notifications() {
        capture("notifications", main.copy(page = SettingsPage.Notifications))
        capture("mail-off", main.copy(page = SettingsPage.Notifications, mail = MailPrefs()))
    }

    @Test
    fun pushOffered() = capture(
        "push-off",
        main.copy(page = SettingsPage.Notifications, push = PushStatus.Unasked)
    )

    @Test
    fun pushOn() = capture(
        "push-on",
        main.copy(page = SettingsPage.Notifications, push = PushStatus.On, pushed = PushPrefs())
    )

    @Test
    fun devices() = capture("devices", main.copy(page = SettingsPage.Devices, devices = listOf(phone, laptop)))

    @Test
    fun devicesUnreachable() = capture(
        "devices-unreachable",
        main.copy(page = SettingsPage.Devices, failure = Failure.Unreachable)
    )

    @Test
    fun licences() = capture("licences", main.copy(page = SettingsPage.Licences, licences = shipped))

    @Test
    fun licence() = capture(
        "licence",
        main.copy(page = SettingsPage.Licence, licences = shipped, licence = shipped.libraries.first())
    )

    private val shipped = ShippedLicences(
        libraries = listOf(
            ShippedLibrary("io.ktor", listOf("ktor-client-core", "ktor-http"), "Apache 2.0", 0),
            ShippedLibrary("Lucide icons", licence = "ISC", text = 1),
            ShippedLibrary("SQLite", licence = "Public domain", text = 2)
        ),
        texts = listOf(
            "Apache License\nVersion 2.0, January 2004\n\nTERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
            "ISC License",
            "SQLite is in the public domain."
        )
    )

    private val team = WorkspaceFate("t", "Studio", "studio", Fate.HandoverNeeded, 2, 0)
    private val solo = WorkspaceFate("s", "Side project", "side", Fate.DeletedWithYou, 0, 4)

    private fun deleting(deletion: Deletion, failure: Failure? = null) =
        main.copy(page = SettingsPage.DeleteAccount, deletion = deletion, failure = failure)

    @Test
    fun deleteAccount() = capture("delete", deleting(Deletion(deletable())))

    @Test
    fun deleteAccountHandover() = capture("delete-handover", deleting(Deletion(deletable(team))))

    @Test
    fun deleteAccountLoneUnsupported() = capture(
        "delete-lone-unsupported",
        deleting(Deletion(deletable(solo, supported = false)))
    )

    @Test
    fun deleteAccountCode() = capture(
        "delete-code",
        deleting(
            Deletion(deletable(solo), ticked = setOf("s"), codeSent = true, code = "1234"),
            Failure.Refused("that code is wrong or has expired")
        )
    )

    /** TRK-213: the server kept the account and used the code up; it says so, and a new code is offered. */
    @Test
    fun deleteAccountServerFailed() = capture(
        "delete-server-failed",
        deleting(
            Deletion(deletable(solo), ticked = setOf("s"), codeSent = true, code = "123456"),
            Failure.Refused(
                "a workspace could not be deleted completely, and your account was kept. " +
                    "Your code is used up: send a new code and try again, which finishes it"
            )
        )
    )

    @Test
    fun deleteAccountDark() = capture("delete-dark", deleting(Deletion(deletable(solo))), dark = true)

    @Test
    fun display() = capture("display", main.copy(picker = SettingsPicker.Display))

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("settings-large") {
        LargeText {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC })) {
                    SettingsContent(main, SettingsActions())
                }
            }
        }
    }

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("main-fr", main.copy(waiting = 3, crashReports = true))
        capture("notifications-fr", main.copy(page = SettingsPage.Notifications))
        capture("delete-fr", deleting(Deletion(deletable(team))))
    }
}
