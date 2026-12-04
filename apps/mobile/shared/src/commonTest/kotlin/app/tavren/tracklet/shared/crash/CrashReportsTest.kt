package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.data.CrashSwitch
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.CrashReportsBuild
import app.tavren.tracklet.model.Vault
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

private const val HOUR = 3_600_000L
private const val DAY = 86_400_000L

private class MemoryVault : Vault {
    val kept = mutableMapOf<String, String>()

    override fun read(name: String): String? = kept[name]

    override fun write(name: String, value: String?) {
        if (value == null) kept.remove(name) else kept[name] = value
    }
}

private fun event(json: String): JsonObject = Json.parseToJsonElement(json).jsonObject

private val build = CrashReportsBuild("https://k@o1.ingest.de.sentry.io/2", "tracklet-android@0.2.0+1", "beta")

private val crash = event(
    """{"exception":{"values":[{"type":"IllegalStateException","value":"no account for ann@example.com",
       "stacktrace":{"frames":[{"module":"app.tavren.tracklet.data.Sync","function":"run","in_app":true},
       {"module":"kotlin.collections","function":"first","in_app":false}]}}]}}"""
)

class CrashReportsTest {
    @Test
    fun theKindIsTheExceptionAndTheNewestFrameOfOurs() {
        assertEquals("exception:IllegalStateException at app.tavren.tracklet.data.Sync.run", kind(crash))
        assertEquals("exception:Error", kind(event("""{"exception":{"values":[{"type":"Error"}]}}""")))
        assertEquals("message", kind(event("""{"message":"boom"}""")))
    }

    @Test
    fun tenOfAKindAndSixtyInAllAnHour() {
        val throttle = Throttle()
        repeat(PER_KIND) { assertTrue(throttle.allow("a", 0)) }
        assertFalse(throttle.allow("a", HOUR - 1))
        assertTrue(throttle.allow("a", HOUR), "a new hour")

        val busy = Throttle()
        repeat(PER_PROCESS) { assertTrue(busy.allow("kind $it", 0)) }
        assertFalse(busy.allow("another", 1))
    }

    @Test
    fun thirtyADayWhateverTheAppRestarts() {
        val vault = MemoryVault()
        repeat(PER_DAY) { assertTrue(DailyCap(vault).allow(DAY + it)) }
        assertFalse(DailyCap(vault).allow(2 * DAY - 1), "a new launch, the same day")
        assertTrue(DailyCap(vault).allow(2 * DAY), "the next day")
    }

    @Test
    fun anEventLeavesScrubbedWhileTheSwitchIsOn() {
        val vault = MemoryVault()
        val switch = CrashSwitch(vault, AppInfo("0.2.0", "Pixel", build))
        val reports = CrashReports(switch, vault) { DAY }

        val sent = assertNotNull(reports.judge(crash))
        assertEquals(Scrub.event(crash), sent)
        assertTrue("[email]" in sent.toString())

        switch.set(false)
        assertNull(reports.judge(crash))
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun theReporterFollowsTheSwitch() = runTest(UnconfinedTestDispatcher()) {
        val vault = MemoryVault()
        val switch = CrashSwitch(vault, AppInfo("0.2.0", "Pixel", build))
        val calls = mutableListOf<String>()
        val reporter = object : Reporter {
            override fun start(build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
                calls += "start ${build.environment}"
            }

            override fun stop() {
                calls += "stop"
            }
        }

        follow(switch, build, CrashReports(switch, vault), reporter, backgroundScope)
        assertEquals(listOf("start beta"), calls, "at once, before anything else runs")

        switch.set(false)
        switch.set(false)
        switch.set(true)
        assertEquals(listOf("start beta", "stop", "start beta"), calls)
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun turnedOffItNeverStarts() = runTest(UnconfinedTestDispatcher()) {
        val vault = MemoryVault().apply { kept["crash-reports"] = "off" }
        val switch = CrashSwitch(vault, AppInfo("0.2.0", "Pixel", build))
        var started = false
        val reporter = object : Reporter {
            override fun start(build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
                started = true
            }

            override fun stop() = Unit
        }
        follow(switch, build, CrashReports(switch, vault), reporter, backgroundScope)
        assertFalse(started)
    }
}
