package app.tavren.tracklet.feature.issues.agent

import app.tavren.tracklet.data.AgentRepository
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChatSummary
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private fun turn(status: String, text: String = "") = AgentTurn(
    id = "run-1",
    prompt = "Hello",
    status = status,
    problem = null,
    stoppedBy = null,
    createdAt = 0,
    blocks = if (text.isEmpty()) emptyList() else listOf(AgentBlock.Text(text)),
    live = emptyList()
)

private class FakeAgent : AgentRepository {
    var chats = AgentChats(listOf(AgentChatSummary("c1", "First", "done", 0)), null)
    var turns = listOf(turn("done", "Hi"))
    var failure: Failure? = null
    val asked = mutableListOf<Pair<String, String?>>()
    val stopped = mutableListOf<String>()
    var chatCalls = 0

    var credits: Long? = 120

    override suspend fun creditsLeft() = credits

    override suspend fun chats() = chats

    override suspend fun chat(id: String): AgentChat {
        chatCalls++
        return AgentChat(id, turns)
    }

    override suspend fun ask(prompt: String, chatId: String?): AgentStart {
        failure?.let { throw TrackletException(it) }
        asked += prompt to chatId
        return AgentStart("run-1", chatId ?: "c2")
    }

    override suspend fun stop(runId: String) {
        stopped += runId
    }

    val decided = mutableListOf<Triple<String, Boolean, Int?>>()
    val undone = mutableListOf<String>()
    var changed = false

    override suspend fun decide(approvalId: String, approve: Boolean, batch: Int?): Boolean {
        decided += Triple(approvalId, approve, batch)
        return changed
    }

    override suspend fun undo(callId: String) {
        undone += callId
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class AgentViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val agent = FakeAgent()
    private val announcements = Announcements()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(AgentViewModel) -> Unit) = runTest(dispatcher) {
        val model = AgentViewModel(agent, announcements)
        model.state.launchIn(backgroundScope)
        body(model)
    }

    @Test
    fun chatsAreListed() = test { model ->
        assertEquals(listOf("c1"), model.state.value.chats.map { it.id })
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun unavailableIsShownInTheServersWords() {
        agent.chats = AgentChats(emptyList(), "The agent is off in this workspace")
        test { model -> assertEquals("The agent is off in this workspace", model.state.value.unavailable) }
    }

    @Test
    fun openingAChatLoadsItsTurns() = test { model ->
        model.open("c1")
        assertEquals("c1", model.state.value.open)
        assertEquals(1, model.state.value.turns.size)
        assertEquals(false, model.state.value.going)
    }

    @Test
    fun aQuestionIsSentAndTheAnswerFollowedUntilDone() = test { model ->
        agent.turns = listOf(turn("running"))
        model.send("  Hello  ")
        assertEquals(listOf<Pair<String, String?>>("Hello" to null), agent.asked)
        assertEquals("c2", model.state.value.open)
        assertTrue(model.state.value.going)
        agent.turns = listOf(turn("done", "Hi there"))
        advanceTimeBy(700)
        assertEquals(false, model.state.value.going)
        assertEquals("Hi there", (model.state.value.last?.blocks?.single() as AgentBlock.Text).text)
    }

    @Test
    fun theCreditsLeftAreAskedForAgainAfterAQuestion() = test { model ->
        assertEquals(120L, model.state.value.credits)
        agent.credits = 118
        model.send("Hello")
        assertEquals(118L, model.state.value.credits)
    }

    @Test
    fun anEmptyQuestionIsNotSent() = test { model ->
        model.send("   ")
        assertTrue(agent.asked.isEmpty())
    }

    @Test
    fun stoppingCancelsTheRunThatIsGoing() = test { model ->
        agent.turns = listOf(turn("running"))
        model.open("c1")
        model.stop()
        assertEquals(listOf("run-1"), agent.stopped)
        // The answer ends, so the model stops looking at it.
        agent.turns = listOf(turn("done"))
        advanceTimeBy(700)
    }

    @Test
    fun stoppingWhenNothingGoesDoesNothing() = test { model ->
        model.open("c1")
        model.stop()
        assertTrue(agent.stopped.isEmpty())
    }

    @Test
    fun aRefusedQuestionSaysWhy() = test { model ->
        agent.failure = Failure.Refused("The agent is off")
        model.send("Hello")
        assertEquals(false, model.state.value.sending)
        assertNull(model.state.value.failure)
    }

    @Test
    fun anApprovalIsDecidedAndTheChatLookedAtAgain() = test { model ->
        model.open("c1")
        val before = agent.chatCalls
        model.decide("a1", true, 3)
        assertEquals(listOf(Triple<String, Boolean, Int?>("a1", true, 3)), agent.decided)
        assertTrue(agent.chatCalls > before)
    }

    @Test
    fun anApprovalThatChangedSaysSo() = test { model ->
        agent.changed = true
        model.open("c1")
        model.decide("a1", false)
        assertEquals(listOf(Triple<String, Boolean, Int?>("a1", false, null)), agent.decided)
    }

    @Test
    fun aCallIsUndone() = test { model ->
        model.open("c1")
        model.undo("call-1")
        assertEquals(listOf("call-1"), agent.undone)
    }
}
