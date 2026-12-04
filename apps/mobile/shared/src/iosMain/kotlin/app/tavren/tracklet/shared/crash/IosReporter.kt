/**
 * Crash reports on iOS: Sentry Cocoa, set up to send crashes and errors and nothing else. The
 * filter reads Cocoa's own event, as Sentry's JSON, and what it masks or removes is written back
 * to that event: the Kotlin SDK's copy of an event does not carry exception texts back to Cocoa.
 */
@file:OptIn(ExperimentalForeignApi::class)

package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.model.CrashReportsBuild
import cocoapods.Sentry.SentryEvent
import cocoapods.Sentry.SentryException
import cocoapods.Sentry.SentryMessage
import cocoapods.Sentry.SentryOptions
import io.sentry.kotlin.multiplatform.Sentry
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.toKString
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import platform.Foundation.NSFileManager
import platform.Foundation.NSLock
import platform.Foundation.NSNumber

actual class Guard actual constructor() {
    private val lock = NSLock()

    actual fun <T> locked(block: () -> T): T {
        lock.lock()
        try {
            return block()
        } finally {
            lock.unlock()
        }
    }
}

actual fun platformReporter(): Reporter = IosReporter()

private class IosReporter : Reporter {
    private var cache: String? = null

    override fun start(build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
        Sentry.initWithPlatformOptions { options ->
            configure(options, build, judge)
            cache = options.cacheDirectoryPath()
        }
    }

    override fun stop() {
        Sentry.close()
        cache?.let { NSFileManager.defaultManager.removeItemAtPath("$it/io.sentry", null) }
    }
}

/** Crashes and errors only: no breadcrumbs, sessions, hangs, traces, screenshots or people. */
internal fun configure(options: SentryOptions, build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
    options.setDsn(build.dsn)
    options.setReleaseName(build.release)
    options.setEnvironment(build.environment)
    options.setSendDefaultPii(false)
    options.setSendClientReports(false)
    options.setMaxBreadcrumbs(0u)
    options.setEnableAutoBreadcrumbTracking(false)
    options.setEnableNetworkBreadcrumbs(false)
    options.setBeforeBreadcrumb({ _ -> null })
    options.setEnableAutoSessionTracking(false)
    options.setEnableAppHangTracking(false)
    options.setEnableWatchdogTerminationTracking(false)
    options.setEnableAutoPerformanceTracing(false)
    options.setEnableNetworkTracking(false)
    options.setEnableCaptureFailedRequests(false)
    options.setEnableUserInteractionTracing(false)
    options.setEnableUIViewControllerTracing(false)
    options.setEnableFileIOTracing(false)
    options.setEnableCoreDataTracing(false)
    options.setEnableMetricKit(false)
    options.setAttachScreenshot(false)
    options.setAttachViewHierarchy(false)
    options.setTracesSampleRate(null)
    options.setBeforeSend({ event -> event?.let { filtered(it, judge) } })
}

/** `event` as `judge` leaves it, or nothing when it may not leave. */
internal fun filtered(event: SentryEvent, judge: (JsonObject) -> JsonObject?): SentryEvent? {
    val kept = judge(json(event.serialize()) as? JsonObject ?: return null) ?: return null
    return event.apply { take(kept) }
}

/** What the filter changed, written back: its masked texts, and what it removed. */
private fun SentryEvent.take(kept: JsonObject) {
    user = null
    request = null
    extra = null
    breadcrumbs = null
    serverName = null
    transaction = null
    modules = null
    (kept["message"] as? JsonObject)?.let { written ->
        val formatted = written.text("formatted") ?: written.text("message").orEmpty()
        message = SentryMessage(formatted = formatted).apply {
            setMessage(written.text("message"))
            setParams((written["params"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.content })
        }
    }
    val values = ((kept["exception"] as? JsonObject)?.get("values") as? JsonArray).orEmpty()
    exceptions?.forEachIndexed { at, one ->
        (one as? SentryException)?.value = (values.getOrNull(at) as? JsonObject)?.text("value")
    }
    tags = (kept["tags"] as? JsonObject)?.mapValues { (_, tag) -> (tag as? JsonPrimitive)?.content.orEmpty() }
    @Suppress("UNCHECKED_CAST")
    context = (kept["contexts"] as? JsonObject)?.let { plain(it) as Map<Any?, Map<Any?, *>> }
}

private fun JsonObject.text(key: String): String? = (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

/** What Cocoa serialised, as JSON: dictionaries, arrays, texts, numbers and booleans. */
internal fun json(value: Any?): JsonElement = when (value) {
    null -> JsonNull
    is String -> JsonPrimitive(value)
    is Boolean -> JsonPrimitive(value)
    is NSNumber -> if (value.objCType?.toKString() == "c") JsonPrimitive(value.boolValue) else number(value)
    is Number -> JsonPrimitive(value)
    is Map<*, *> -> JsonObject(value.entries.associate { (key, part) -> key.toString() to json(part) })
    is List<*> -> JsonArray(value.map(::json))
    else -> JsonPrimitive(value.toString())
}

private fun number(value: NSNumber): JsonPrimitive {
    val whole = value.longLongValue
    return if (whole.toDouble() == value.doubleValue) JsonPrimitive(whole) else JsonPrimitive(value.doubleValue)
}

/** JSON as Foundation takes it, for Cocoa's dictionaries. */
internal fun plain(value: JsonElement): Any? = when (value) {
    is JsonNull -> null

    is JsonObject -> value.mapValues { (_, part) -> plain(part) }

    is JsonArray -> value.map(::plain)

    is JsonPrimitive -> when {
        value.isString -> value.content
        value.booleanOrNull != null -> value.booleanOrNull
        value.longOrNull != null -> value.longOrNull
        else -> value.doubleOrNull
    }
}
