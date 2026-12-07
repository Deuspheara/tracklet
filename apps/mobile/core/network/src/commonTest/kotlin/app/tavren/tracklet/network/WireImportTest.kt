package app.tavren.tracklet.network

import app.tavren.tracklet.model.ImportColumn
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** TRK-258: a CSV import's report as the server writes it. */
class WireImportTest {
    @Test
    fun theReportKeepsItsColumnsProblemsAndWhatWasMade() {
        val report = Json.parseToJsonElement(
            """{"headers":["Name","Due","Misc"],"columns":["title","due_date",null],"rows":4,"ready":3,
            "preview":["A","B"],"problems":[{"row":3,"message":"No title"}],"new_labels":["bug"],
            "created":["x","y"]}"""
        ).jsonObject.toImportReport()
        assertEquals(listOf("Name", "Due", "Misc"), report.headers)
        assertEquals(listOf(ImportColumn.Title, ImportColumn.DueDate, null), report.columns)
        assertEquals(4, report.rows)
        assertEquals(3, report.ready)
        assertEquals("No title", report.problems.single().message)
        assertEquals(listOf("bug"), report.newLabels)
        assertEquals(listOf("x", "y"), report.created)
    }
}
