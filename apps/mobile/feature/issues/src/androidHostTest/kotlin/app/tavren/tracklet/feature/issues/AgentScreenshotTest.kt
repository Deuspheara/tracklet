package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.agent.AgentActions
import app.tavren.tracklet.feature.issues.agent.AgentContent
import app.tavren.tracklet.feature.issues.agent.AgentState
import app.tavren.tracklet.model.AgentApproval
import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentChatSummary
import app.tavren.tracklet.model.AgentIssue
import app.tavren.tracklet.model.AgentResult
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

/** TRK-254: the agent, wide windows. */
class AgentScreenshotTest : ScreenshotSuite() {
    private val chats = listOf(
        AgentChatSummary("c1", "Plan the checkout project", "running", 0),
        AgentChatSummary("c2", "Which issues are late?", "done", 0),
        AgentChatSummary("c3", "Move the loyalty issues to next cycle", "done", 0)
    )

    private fun turn(prompt: String, status: String, blocks: List<AgentBlock>, live: List<AgentBlock> = emptyList()) =
        AgentTurn("r", prompt, status, null, null, 0, blocks, live)

    private val finished = turn(
        "Which issues are late?",
        "done",
        listOf(
            AgentBlock.Tool("search_issues", "done", "Searched 3 issues due before today", null),
            AgentBlock.Text("Three issues are late: TRK-12 and TRK-15 on Checkout, and TRK-31 on Delivery.")
        )
    )

    private val going = turn(
        "Plan the checkout project",
        "running",
        listOf(AgentBlock.Tool("list_projects", "done", "Read the project Checkout", null)),
        listOf(
            AgentBlock.Text("The project has two milestones. I would start with"),
            AgentBlock.Calling("create_issue")
        )
    )

    private val open = AgentState(chats = chats, loading = false, open = "c2", turns = listOf(finished), credits = 372)

    @Composable
    private fun Window(look: Look, dark: Boolean, state: AgentState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { AgentContent(state, AgentActions()) }
        }
    }

    @Test
    fun answered() = screenshot("agent-answered-1000", width = 1000, height = 520) {
        Window(Look.Material, false, open)
    }

    @Test
    fun answeredDark() = screenshot("agent-answered-dark-1000", width = 1000, height = 520) {
        Window(Look.Desktop, true, open)
    }

    @Test
    fun writing() = screenshot("agent-writing-1000", width = 1000, height = 520) {
        Window(Look.Material, false, open.copy(open = "c1", turns = listOf(going)))
    }

    @Test
    fun waitingForApproval() = screenshot("agent-waiting-1000", width = 1000, height = 520) {
        Window(Look.Material, false, open.copy(open = "c1", turns = listOf(going.copy(status = "waiting"))))
    }

    @Test
    fun answeredFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("agent-answered-fr-1000", width = 1000, height = 520) { Window(Look.Material, false, open) }
    }

    @Test
    fun unavailable() = screenshot("agent-unavailable-1000", width = 1000, height = 360) {
        Window(
            Look.Material,
            false,
            open.copy(unavailable = "The agent is off in this workspace. An admin can turn it on.")
        )
    }

    @Test
    fun empty() = screenshot("agent-empty-1000", width = 1000, height = 360) {
        Window(Look.Material, false, AgentState(loading = false))
    }

    @Test
    fun emptyDark() = screenshot("agent-empty-dark-1000", width = 1000, height = 360) {
        Window(Look.Desktop, true, AgentState(loading = false))
    }

    private val approval = AgentApproval(
        "a1", "destructive", "Close 3 issues in the Checkout project", "write", true, "u", "Sam", 0, false
    )

    private val steps = turn(
        "Close the finished checkout issues",
        "waiting",
        listOf(
            AgentBlock.Tool(
                "search_issues",
                "done",
                "Searched 3 issues in Checkout",
                null,
                result = AgentResult.Issues(
                    listOf(
                        AgentIssue("TRK-12", "Pay with a saved card", "Done", "Sam", "Checkout"),
                        AgentIssue("TRK-15", "Receipt by email", "Done", null, "Checkout")
                    ),
                    total = 8
                )
            ),
            AgentBlock.Tool("create_issue", "done", "Created TRK-40", null, call = "k", canUndo = true),
            AgentBlock.Tool("update_issue", "waiting", "Close 3 issues", null, call = "k2", approval = approval)
        )
    )

    @Test
    fun stepsWithAnApproval() = screenshot("agent-steps-1000", width = 1000, height = 640) {
        Window(Look.Material, false, open.copy(open = "c1", turns = listOf(steps), batch = 5))
    }

    @Test
    fun stepsDark() = screenshot("agent-steps-dark-1000", width = 1000, height = 640) {
        Window(Look.Desktop, true, open.copy(open = "c1", turns = listOf(steps), batch = 5))
    }
}
