/** Crash reports on Android: Sentry's Android SDK, set up to send errors and nothing else. */
package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.model.CrashReportsBuild
import io.sentry.SentryEvent
import io.sentry.android.core.SentryAndroidOptions
import io.sentry.kotlin.multiplatform.Sentry
import java.io.File
import java.io.StringReader
import java.io.StringWriter
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

actual class Guard actual constructor() {
    private val lock = Any()

    actual fun <T> locked(block: () -> T): T = synchronized(lock, block)
}

actual fun platformReporter(): Reporter = AndroidReporter()

private class AndroidReporter : Reporter {
    @Volatile private var cache: String? = null

    override fun start(build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
        Sentry.initWithPlatformOptions { options ->
            configure(options, build, judge)
            cache = options.cacheDirPath
        }
    }

    override fun stop() {
        Sentry.close()
        cache?.let { File(it).deleteRecursively() }
    }
}

/** Errors, crashes and freezes (ANRs) only: no breadcrumbs, sessions, traces, screenshots or people. */
internal fun configure(options: SentryAndroidOptions, build: CrashReportsBuild, judge: (JsonObject) -> JsonObject?) {
    options.dsn = build.dsn
    options.release = build.release
    options.environment = build.environment
    options.addInAppInclude(IN_APP)
    options.isSendDefaultPii = false
    options.isSendClientReports = false
    options.maxBreadcrumbs = 0
    options.setBeforeBreadcrumb { _, _ -> null }
    options.isEnableActivityLifecycleBreadcrumbs = false
    options.isEnableAppLifecycleBreadcrumbs = false
    options.isEnableSystemEventBreadcrumbs = false
    options.isEnableAppComponentBreadcrumbs = false
    options.isEnableNetworkEventBreadcrumbs = false
    options.isEnableUserInteractionBreadcrumbs = false
    options.isEnableAutoSessionTracking = false
    options.tracesSampleRate = null
    options.isEnableAutoActivityLifecycleTracing = false
    options.isEnableUserInteractionTracing = false
    options.isEnableFramesTracking = false
    options.isAttachScreenshot = false
    options.isAttachViewHierarchy = false
    options.isAnrEnabled = true
    options.isAttachAnrThreadDump = false
    options.isReportHistoricalAnrs = false
    options.setBeforeSend { event, _ -> filtered(event, options, judge) }
}

/** The event as Sentry's JSON, through `judge`, and back; nothing when it may not leave. */
internal fun filtered(
    event: SentryEvent,
    options: SentryAndroidOptions,
    judge: (JsonObject) -> JsonObject?
): SentryEvent? = runCatching {
    val written = StringWriter().also { options.serializer.serialize(event, it) }.toString()
    val kept = judge(Json.parseToJsonElement(written) as JsonObject) ?: return null
    options.serializer.deserialize(StringReader(kept.toString()), SentryEvent::class.java)
}.getOrNull()
