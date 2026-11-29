package app.tavren.tracklet.feature.settings

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.PushStatus
import app.tavren.tracklet.model.ShippedLibrary
import app.tavren.tracklet.model.ShippedLicences
import app.tavren.tracklet.model.WorkspaceRef
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.datetime.TimeZone

private const val NOW = 10_800_000L

class SettingsScreenshotTest : ScreenshotSuite() {
    private val signed = Signed(
        "Ada Lovelace",
        "ada@demo.test",
        here,
        listOf(here, WorkspaceRef("s", "Side project", "side")),
        "https://tracklet.example",
        "1.0.0"
    )

    private val main = SettingsState(signed, mail = MailPrefs(enabled = true))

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
    fun unsent() = capture("unsent", main.copy(waiting = 3))

    @Test
    fun notifications() = capture("notifications", main.copy(page = SettingsPage.Notifications))

    @Test
    fun mailOff() = capture("mail-off", main.copy(page = SettingsPage.Notifications, mail = MailPrefs()))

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
}
