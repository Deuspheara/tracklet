package app.tavren.tracklet.network

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** TRK-257: a team's triage queue and archive as the server writes them. */
class WireTriageTest {
    private fun json(text: String) = Json.parseToJsonElement(text).jsonObject

    @Test
    fun theQueueKeepsItsRuleAndTheIssuesWaiting() {
        val queue = json(
            """{"enabled":true,"require_priority":true,"snoozed":2,"waiting":[
            {"issue":{"id":"i","identifier":"ENG-1","title":"Crash","priority":0,"state_id":"s"},
             "snoozed_until":null},
            {"issue":{"id":"j","identifier":"ENG-2","title":"Slow","priority":2,"state_id":"s"},
             "snoozed_until":99}]}"""
        ).toTriageQueue()
        assertTrue(queue.enabled)
        assertTrue(queue.requirePriority)
        assertEquals(2, queue.snoozed)
        assertEquals(listOf("ENG-1", "ENG-2"), queue.waiting.map { it.identifier })
        assertNull(queue.waiting[0].snoozedUntil)
        assertEquals(99L, queue.waiting[1].snoozedUntil)
    }

    @Test
    fun theArchiveKeepsWhatWasPutAway() {
        val archive = json(
            """{"kept_days":30,"issues":[{"issue":{"id":"a","identifier":"ENG-1","title":"Old"},"at":5}],
            "deleted":[],"projects":[{"id":"p","name":"Atlas","at":7}],"cycles":[]}"""
        ).toTeamArchive()
        assertEquals(30, archive.keptDays)
        assertEquals("Old", archive.issues.single().title)
        assertEquals("Atlas", archive.projects.single().name)
        assertEquals(false, archive.isEmpty)
        assertTrue(
            json("""{"kept_days":1,"issues":[],"deleted":[],"projects":[],"cycles":[]}""").toTeamArchive().isEmpty
        )
    }
}
