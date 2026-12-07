package app.tavren.tracklet.network

import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentResult
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** TRK-254: the agent's chats as the server writes them. */
class WireAgentTest {
    private fun json(text: String) = Json.parseToJsonElement(text).jsonObject

    @Test
    fun chatsAreListedAndTheReasonItIsOffIsKept() {
        val chats = json("""{"chats":[{"id":"a","title":"Plan","status":"running","used_at":5}],"unavailable":"Off"}""")
            .toAgentChats()
        assertEquals("a", chats.chats.single().id)
        assertEquals("Off", chats.unavailable)
        assertTrue(chats.chats.single().going)
    }

    @Test
    fun aChatKeepsItsAnswersAndWhatIsBeingWritten() {
        val chat = json(
            """{"id":"c","turns":[{"id":"t","prompt":"Hi","status":"running","problem":null,
            "blocks":[{"type":"text","text":"Hello"},
            {"type":"tool","name":"list_projects","status":"done","summary":"Read","problem":null},
            {"type":"mystery"}],
            "live":[{"type":"calling","name":"create_issue"}]}]}"""
        ).toAgentChat()
        val turn = chat.turns.single()
        assertTrue(turn.going)
        assertEquals(2, turn.blocks.size)
        assertEquals(AgentBlock.Text("Hello"), turn.blocks.first())
        assertEquals(listOf<AgentBlock>(AgentBlock.Calling("create_issue")), turn.live)
        assertNull(turn.problem)
    }

    @Test
    fun aStartedRunNamesItsChat() {
        val start = checkNotNull(json("""{"id":"r","chat":"c"}""").toAgentStart())
        assertEquals("r", start.run)
        assertEquals("c", start.chat)
    }

    @Test
    fun aToolKeepsItsApprovalUndoAndAnIssuesCard() {
        val chat = json(
            """{"id":"c","batch":4,"turns":[{"id":"t","prompt":"Hi","status":"waiting","problem":null,
            "blocks":[
            {"type":"tool","name":"update_issue","status":"waiting","summary":"Close TRK-1","call":"k1",
             "approval":{"id":"a1","why":"destructive","tool":"update_issue","run_id":"r","summary":"Close TRK-1",
             "effect":"write","rows":1,"requested_for":"u","requested_name":"Sam","created_at":1,"expires_at":9,
             "hidden":false}},
            {"type":"tool","name":"search_issues","status":"done","summary":"Searched","call":"k2","can_undo":true,
             "result":{"issues":[{"identifier":"TRK-1","title":"Fix","state":{"name":"Todo","kind":1},
             "assignee":"Sam"}],"total":9}}],"live":[]}]}"""
        ).toAgentChat()
        assertEquals(4, chat.batch)
        val (ask, found) = chat.turns.single().blocks.map { it as AgentBlock.Tool }
        val approval = checkNotNull(ask.approval)
        assertEquals("a1", approval.id)
        assertTrue(approval.canBatch)
        assertEquals("Sam", approval.requestedName)
        assertTrue(found.canUndo)
        assertEquals("k2", found.call)
        val issues = found.result as AgentResult.Issues
        assertEquals(9, issues.total)
        assertEquals("Todo", issues.issues.single().state)
    }

    @Test
    fun resultsAreOnlyKeptForNamedListsAndProjects() {
        assertEquals(
            AgentResult.Names(listOf("Bug", "Feature")),
            json("""{"labels":[{"name":"Bug"},{"name":"Feature"}]}""").toAgentResult()
        )
        assertNull(json("""{"ok":true}""").toAgentResult())
        val projects = json("""{"projects":[{"name":"Checkout","status":"started","done":2,"issues":5}]}""")
            .toAgentResult() as AgentResult.Projects
        assertEquals(5, projects.projects.single().issues)
    }
}
