/** What somebody does with the app, as both the profile and the benchmarks do it. */
package app.tavren.tracklet.baselineprofile

import androidx.benchmark.macro.MacrobenchmarkScope
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.Until
import java.util.regex.Pattern

const val APP = "app.tavren.tracklet"

/** An argument of the run: `-Pandroid.testInstrumentationRunnerArguments.<name>=<value>`. */
private fun argument(name: String, fallback: String) =
    InstrumentationRegistry.getArguments().getString(name) ?: fallback

private val identifier = By.text(Pattern.compile("[A-Z]{2,}-\\d+"))

private const val WAIT = 30_000L
private const val SHORT = 3_000L
private const val ASKS = 3

private fun MacrobenchmarkScope.find(what: BySelector) =
    checkNotNull(device.wait(Until.findObject(what), WAIT)) { "not on screen: $what" }

/** The app from nothing to its first list, signing in the first time. */
fun MacrobenchmarkScope.start() {
    startActivityAndWait()
    val welcome = device.wait(Until.findObject(By.text("Get started")), SHORT) ?: return
    welcome.click()
    // The email of the seeded owner (`just seed`).
    val fields = By.clazz("android.widget.EditText")
    val email = argument("email", "ada0@demo.test")
    find(fields).text = email
    // The server says which ways in it offers when the email changes, and a change made while it
    // is still answering asks nothing: change it again until the way in is offered.
    val withoutCode = By.text("Sign in without a code")
    repeat(ASKS) {
        if (device.wait(Until.hasObject(withoutCode), SHORT)) return@repeat
        find(fields).text = "${email}x"
        find(fields).text = email
    }
    find(withoutCode).click()
    find(identifier)
    device.wait(Until.findObject(By.text("Not now")), SHORT)?.click()
}

/** A team's whole list, the longest one there is. */
fun MacrobenchmarkScope.openTeamList() {
    val team = argument("team", "Engineering")
    if (device.hasObject(By.text(team)) && device.hasObject(identifier)) return
    find(By.desc("Switch view")).click()
    find(By.text("Teams")).click()
    find(By.text(team)).click()
    find(identifier)
}

/** Down the list and back up. */
fun MacrobenchmarkScope.scrollList() {
    val list = find(By.scrollable(true))
    // Clear of the system's gesture areas, or a fling leaves the app.
    list.setGestureMargin(device.displayWidth / 5)
    repeat(FLINGS) { list.fling(Direction.DOWN) }
    repeat(FLINGS) { list.fling(Direction.UP) }
    device.waitForIdle()
}

fun MacrobenchmarkScope.openIssueAndBack() {
    find(identifier).click()
    device.waitForIdle()
    device.pressBack()
    find(identifier)
}

fun MacrobenchmarkScope.search() {
    find(By.text("Search")).click()
    find(By.clazz("android.widget.EditText")).text = "issue"
    find(identifier)
}

private const val FLINGS = 4
