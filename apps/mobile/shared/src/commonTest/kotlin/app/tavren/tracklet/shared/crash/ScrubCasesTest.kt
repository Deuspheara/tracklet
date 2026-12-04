package app.tavren.tracklet.shared.crash

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The table every Tracklet reporter runs (docs/sentry.md), on the JVM and on the iOS simulator. */
class ScrubCasesTest {
    private val cases = Json.parseToJsonElement(SCRUB_CASES_JSON).jsonObject.getValue("cases").jsonArray

    @Test
    fun everyCaseOfTheSharedTable() {
        assertTrue(cases.size >= 40, "the table was read whole")
        val wrong = cases.map { it.jsonObject }.mapNotNull { case ->
            val name = case.getValue("name").jsonPrimitive.content
            val got = Scrub.event(case.getValue("event").jsonObject)
            val expected = case.getValue("expected") as JsonObject
            "$name\n  expected $expected\n  got      $got".takeIf { got != expected }
        }
        assertEquals(emptyList(), wrong)
    }
}
