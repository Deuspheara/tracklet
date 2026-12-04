/**
 * Crash reports from the phone to Sentry (docs/sentry.md): errors only, from official builds,
 * while "Send crash reports" is on. Every event passes [CrashReports.judge] before it leaves.
 */
package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.data.CrashSwitch
import app.tavren.tracklet.model.CrashReportsBuild
import app.tavren.tracklet.model.Vault
import kotlin.time.Clock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/** The app's own code, which names a crash's kind and which Sentry shows first. */
const val IN_APP = "app.tavren.tracklet"

/**
 * What decides whether an event leaves, and what of it: the switch, the hourly throttle, the
 * daily cap, then [Scrub]. Called by the SDK on whichever thread reports, so one at a time.
 */
class CrashReports(
    private val switch: CrashSwitch,
    vault: Vault,
    private val now: () -> Long = { Clock.System.now().toEpochMilliseconds() }
) {
    private val throttle = Throttle()
    private val cap = DailyCap(vault)
    private val guard = Guard()

    /** The event to send, or null when none may leave. */
    fun judge(event: JsonObject): JsonObject? {
        if (!switch.on.value) return null
        val allowed = guard.locked {
            val at = now()
            throttle.allow(kind(event), at) && cap.allow(at)
        }
        return if (allowed) Scrub.event(event) else null
    }
}

/**
 * What the throttle counts an event as: the type of its last exception and the newest frame of the
 * app's own code in it, or else that it is a message.
 */
fun kind(event: JsonObject): String {
    val exception = ((event["exception"] as? JsonObject)?.get("values") as? JsonArray)?.lastOrNull() as? JsonObject
        ?: return "message"
    val type = (exception["type"] as? JsonPrimitive)?.content ?: "?"
    val frames = ((exception["stacktrace"] as? JsonObject)?.get("frames") as? JsonArray).orEmpty()
    val ours = frames.asReversed().filterIsInstance<JsonObject>().firstOrNull { frame ->
        (frame["in_app"] as? JsonPrimitive)?.booleanOrNull == true
    }
    val where = ours?.let { frame ->
        listOf("module", "function").mapNotNull { (frame[it] as? JsonPrimitive)?.content }.joinToString(".")
    }
    return if (where.isNullOrEmpty()) "exception:$type" else "exception:$type at $where"
}

/** Where the platform's Sentry SDK is started and stopped. */
interface Reporter {
    /** Report to `build`, passing each event through `judge`. */
    fun start(build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?)

    /** Stop, and forget the reports not sent yet. */
    fun stop()
}

/**
 * Report while the switch is on: at once when it already is, so that a crash at launch is caught,
 * then as it is turned off and on again.
 */
fun follow(
    switch: CrashSwitch,
    build: CrashReportsBuild,
    reports: CrashReports,
    reporter: Reporter,
    scope: CoroutineScope
) {
    var running = switch.on.value
    if (running) reporter.start(build, reports::judge)
    scope.launch {
        switch.on.collect { on ->
            if (on == running) return@collect
            running = on
            if (on) reporter.start(build, reports::judge) else reporter.stop()
        }
    }
}

/** The platform's [Reporter]. */
expect fun platformReporter(): Reporter

/** One caller at a time. */
expect class Guard() {
    fun <T> locked(block: () -> T): T
}
