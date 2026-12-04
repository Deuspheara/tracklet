package app.tavren.tracklet.shared.crash

import app.tavren.tracklet.model.CrashReportsBuild
import io.sentry.JsonSerializer
import io.sentry.SentryEvent
import io.sentry.android.core.SentryAndroidOptions
import java.io.StringReader
import java.io.StringWriter
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Sentry's Android event, through the filter and back, as the SDK hands it over. */
class AndroidReporterTest {
    private val options = SentryAndroidOptions().apply { setSerializer(JsonSerializer(this)) }

    private fun android(json: String): SentryEvent =
        options.serializer.deserialize(StringReader(json), SentryEvent::class.java)!!

    private fun written(event: SentryEvent): JsonObject =
        Json.parseToJsonElement(StringWriter().also { options.serializer.serialize(event, it) }.toString()).jsonObject

    private val crash = """
        {"event_id":"0123456789abcdef0123456789abcdef","platform":"java","level":"fatal",
         "release":"tracklet-android@0.2.0-beta.3+1796400000","environment":"beta",
         "message":{"formatted":"no account for ann@example.com","message":"no account for %s",
           "params":["ann@example.com"]},
         "exception":{"values":[{"type":"IllegalStateException","value":"token=abcdef0123 for \"Salary review\"",
           "module":"java.lang","stacktrace":{"frames":[{"module":"app.tavren.tracklet.data.Sync",
           "function":"run","in_app":true,"vars":{"draft":"Layoffs"},"context_line":"val x = 1"}]}}]},
         "tags":{"screen":"issue at https://tracklet.example/app/acme?draft=1"},
         "user":{"id":"installation-1","ip_address":"{{auto}}"},
         "request":{"url":"https://tracklet.example/app/acme"},
         "extra":{"draft":"Layoffs list"},
         "breadcrumbs":[{"message":"clicked Salary review"}],
         "server_name":"Ann's Pixel","transaction":"MainActivity",
         "contexts":{"device":{"name":"Ann's Pixel","model":"Pixel 8","family":"Pixel"},
           "os":{"name":"Android","version":"16"},"app":{"app_identifier":"app.tavren.tracklet"},
           "culture":{"locale":"fr_FR","timezone":"Europe/Paris"}}}
    """.trimIndent()

    @Test
    fun whatMayNotLeaveIsMaskedOrRemoved() {
        val sent = written(assertNotNull(filtered(android(crash), options, Scrub::event)))

        for (gone in listOf("user", "request", "extra", "breadcrumbs", "server_name", "transaction")) {
            assertFalse(gone in sent, "$gone is removed")
        }
        val message = sent.getValue("message").jsonObject
        assertEquals("no account for [email]", message.getValue("formatted").jsonPrimitive.content)
        assertEquals("[email]", message.getValue("params").jsonArray.single().jsonPrimitive.content)
        val exception = sent.getValue("exception").jsonObject.getValue("values").jsonArray.single().jsonObject
        assertEquals("token=[token] for \"[text]\"", exception.getValue("value").jsonPrimitive.content)
        val frame = exception.getValue("stacktrace").jsonObject.getValue("frames").jsonArray.single().jsonObject
        assertFalse("vars" in frame || "context_line" in frame, "frames keep where they are only")
        assertEquals("run", frame.getValue("function").jsonPrimitive.content)
        assertEquals(
            "issue at https://tracklet.example/app/acme?[query]",
            sent.getValue("tags").jsonObject.getValue("screen").jsonPrimitive.content
        )
        val contexts = sent.getValue("contexts").jsonObject
        assertEquals(setOf("device", "os", "app"), contexts.keys)
        assertFalse("name" in contexts.getValue("device").jsonObject)
        assertEquals("Pixel 8", contexts.getValue("device").jsonObject.getValue("model").jsonPrimitive.content)
        assertEquals("tracklet-android@0.2.0-beta.3+1796400000", sent.getValue("release").jsonPrimitive.content)
        assertEquals("beta", sent.getValue("environment").jsonPrimitive.content)
    }

    @Test
    fun anEventTheJudgeRefusesIsNotSent() {
        assertNull(filtered(android(crash), options) { null })
    }

    @Test
    fun theSdkIsSetUpToSendErrorsAndNothingElse() {
        val set = SentryAndroidOptions()
        configure(set, CrashReportsBuild("https://k@o1.ingest.de.sentry.io/2", "r", "beta")) { it }

        assertEquals("https://k@o1.ingest.de.sentry.io/2", set.dsn)
        assertEquals("r", set.release)
        assertEquals("beta", set.environment)
        assertEquals(0, set.maxBreadcrumbs)
        assertFalse(set.isSendDefaultPii)
        assertFalse(set.isEnableAutoSessionTracking)
        assertNull(set.tracesSampleRate)
        assertFalse(set.isAttachScreenshot || set.isAttachViewHierarchy || set.isAttachAnrThreadDump)
        assertFalse(set.isEnableActivityLifecycleBreadcrumbs || set.isEnableNetworkEventBreadcrumbs)
        assertTrue(set.isAnrEnabled, "freezes are reported (TRK-190)")
        assertTrue(IN_APP in set.inAppIncludes)
        assertNotNull(set.beforeSend)
    }
}
