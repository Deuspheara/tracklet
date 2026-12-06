package app.tavren.tracklet.network

import app.tavren.tracklet.model.AgentBlock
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
}
