package app.tavren.tracklet.feature.auth

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

/** Every state of sign-in. */
class SignInScreenshotTest : ScreenshotSuite() {
    private val email = SignInState(
        server = "https://tracklet.example",
        email = "ada@demo.test",
        step = SignInStep.Email
    )
    private val code = email.copy(step = SignInStep.Code, code = "481", resendIn = 24)

    private fun capture(name: String, state: SignInState, dark: Boolean = false) = screenshot(name) {
        TrackletTheme(dark = dark) { SignInContent(state, {}, onOpenMail = {}) }
    }

    @Test
    fun welcome() = capture("welcome", SignInState(server = "https://tracklet.example"))

    @Test
    fun welcomeDark() = capture("welcome-dark", SignInState(server = "https://tracklet.example"), dark = true)

    @Test
    fun email() = capture("email", email)

    @Test
    fun emailBusy() = capture("email-busy", email.copy(busy = true))

    @Test
    fun unreachable() = capture("email-unreachable", email.copy(failure = Failure.Unreachable, changingServer = true))

    @Test
    fun code() = capture("code", code)

    @Test
    fun codeDark() = capture("code-dark", code, dark = true)

    @Test
    fun codeRefused() = capture(
        "code-refused",
        code.copy(code = "", resendIn = 0, failure = Failure.Refused("invalid or expired code"))
    )

    @Test
    fun tooMany() = capture(
        "code-limited",
        code.copy(code = "", failure = Failure.Refused("too many attempts, try again later"))
    )

    @Test
    fun letters() = capture("code-letters", code.copy(digitCodes = false, code = "ABCD-EFGH"))

    @Test
    fun confirm() = capture(
        "confirm-link",
        email.copy(confirm = LinkConfirmation("https://tracklet.example", "grace@demo.test", "ml_a"))
    )

    @Test
    fun stalled() = screenshot("stalled") {
        TrackletTheme(dark = false) { Stalled(Failure.Unreachable, onRetry = {}, onLogOut = {}) }
    }

    @Test
    fun updateRequired() = screenshot("update-required") {
        TrackletTheme(dark = false) { UpdateRequired(onRetry = {}) }
    }

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("email-large") {
        LargeText {
            TrackletTheme(dark = false) { SignInContent(email, {}, onOpenMail = {}) }
        }
    }

    @Test
    fun emailInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("email-fr", email.copy(failure = Failure.Unreachable))
    }

    @Test
    fun codeInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("code-fr", code)
    }

    @Test
    fun updateRequiredInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("update-required-fr") { TrackletTheme(dark = false) { UpdateRequired(onRetry = {}) } }
    }
}
