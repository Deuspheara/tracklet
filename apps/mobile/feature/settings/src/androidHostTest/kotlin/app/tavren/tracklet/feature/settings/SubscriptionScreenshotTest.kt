package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.MailPrefs
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

class SubscriptionScreenshotTest : ScreenshotSuite() {
    private val main = SettingsState(
        Signed("Ada Moreau", "ada@demo.test", here, listOf(here), "https://tracklet.example", "1.0.0"),
        mail = MailPrefs(enabled = true),
        plan = AccountPlan(AccountPlan.Tier.Individual, 380, 400, 1_288_490_188, 21_474_836_480)
    )

    private fun capture(name: String, state: SettingsState) = screenshot("settings-$name") {
        TrackletTheme(dark = false) { SettingsContent(state, SettingsActions()) }
    }

    private fun both(suffix: String) {
        capture("main-plan$suffix", main)
        capture("subscription$suffix", main.copy(page = SettingsPage.Subscription))
    }

    @Test
    fun english() = both("")

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        both("-fr")
    }
}
