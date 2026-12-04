@file:OptIn(ExperimentalForeignApi::class)

package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.model.CrashReportsBuild
import cocoapods.Sentry.SentryBreadcrumb
import cocoapods.Sentry.SentryEvent
import cocoapods.Sentry.SentryException
import cocoapods.Sentry.SentryMessage
import cocoapods.Sentry.SentryOptions
import cocoapods.Sentry.SentryUser
import cocoapods.Sentry.kSentryLevelError
import io.sentry.kotlin.multiplatform.Sentry
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.cinterop.ExperimentalForeignApi

/** Cocoa's event, through the filter, with what it changed written back. */
class IosReporterTest {
    private fun crash() = SentryEvent(kSentryLevelError).apply {
        message = SentryMessage(formatted = "no account for ann@example.com").apply {
            setMessage("no account for %s")
            setParams(listOf("ann@example.com"))
        }
        exceptions = listOf(SentryException(value = "token=abcdef0123 for \"Salary review\"", type = "NSException"))
        tags = mapOf("screen" to "issue at https://tracklet.example/app/acme?draft=1")
        user = SentryUser(userId = "installation-1")
        extra = mapOf("draft" to "Layoffs list")
        breadcrumbs = listOf(SentryBreadcrumb().apply { setMessage("clicked Salary review") })
        serverName = "Ann's iPhone"
        transaction = "IssueView"
        this.context = mapOf<Any?, Map<Any?, *>>(
            "device" to mapOf("name" to "Ann's iPhone", "model" to "iPhone17,1"),
            "os" to mapOf("name" to "iOS", "version" to "26.1"),
            "culture" to mapOf("locale" to "fr_FR")
        )
        releaseName = "tracklet-ios@0.2.0-beta.3+1796400000"
    }

    @Test
    fun whatMayNotLeaveIsMaskedOrRemoved() {
        val sent = assertNotNull(filtered(crash(), Scrub::event))

        assertNull(sent.user)
        assertNull(sent.extra)
        assertNull(sent.breadcrumbs)
        assertNull(sent.serverName)
        assertNull(sent.transaction)
        assertEquals("no account for [email]", sent.message?.formatted)
        assertEquals(listOf("[email]"), sent.message?.params)
        assertEquals("token=[token] for \"[text]\"", (sent.exceptions?.single() as SentryException).value)
        assertEquals("issue at https://tracklet.example/app/acme?[query]", sent.tags?.get("screen"))
        val contexts = assertNotNull(sent.context)
        assertEquals(setOf<Any?>("device", "os"), contexts.keys)
        val device = assertNotNull(contexts["device"] as? Map<*, *>)
        assertFalse("name" in device.keys)
        assertEquals("iPhone17,1", device["model"])
        assertEquals("tracklet-ios@0.2.0-beta.3+1796400000", sent.releaseName)
    }

    @Test
    fun anEventTheJudgeRefusesIsNotSent() {
        assertNull(filtered(crash()) { null })
    }

    @Test
    fun theSdkIsSetUpToSendCrashesAndErrorsAndNothingElse() {
        val set = SentryOptions()
        configure(set, CrashReportsBuild("https://k@o1.ingest.de.sentry.io/2", "r", "beta")) { it }

        assertEquals("https://k@o1.ingest.de.sentry.io/2", set.dsn())
        assertEquals("r", set.releaseName())
        assertEquals("beta", set.environment())
        assertEquals(0u, set.maxBreadcrumbs())
        assertFalse(set.sendDefaultPii())
        assertFalse(set.enableAutoSessionTracking())
        assertFalse(set.enableAppHangTracking(), "hangs are not reported (TRK-190)")
        assertFalse(set.enableWatchdogTerminationTracking())
        assertFalse(set.enableCaptureFailedRequests())
        assertFalse(set.enableAutoBreadcrumbTracking() || set.enableNetworkBreadcrumbs())
        assertFalse(set.attachScreenshot() || set.attachViewHierarchy())
        assertNull(set.tracesSampleRate())
        assertTrue(set.enableCrashHandler())
        assertNotNull(set.beforeSend())
    }

    @Test
    fun itStartsAndStopsWithTheSwitch() {
        val reporter = platformReporter()
        reporter.start(
            CrashReportsBuild("https://key@o1.ingest.de.sentry.io/2", "tracklet-ios@0.0.0+1", "development")
        ) {
            null
        }
        assertTrue(Sentry.isEnabled())
        reporter.stop()
        assertFalse(Sentry.isEnabled())
    }
}
