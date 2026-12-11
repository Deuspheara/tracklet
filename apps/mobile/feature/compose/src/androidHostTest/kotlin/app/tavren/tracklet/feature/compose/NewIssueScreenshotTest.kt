package app.tavren.tracklet.feature.compose

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.WorkflowState
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

class NewIssueScreenshotTest : ScreenshotSuite() {
    private val team =
        Team("team", "ENG", "Engineering", listOf("me"), listOf(WorkflowState("todo", "Todo", StateKind.Todo)))
    private val empty = NewIssueState(
        directory = Directory("w", "Demo", "me", listOf(team), emptyList()),
        teams = listOf(team),
        team = team,
        issue = Issue("", "", "", "team", "todo", Priority.None)
    )
    private val written = empty.copy(
        issue = empty.issue.copy(title = "A crash when the app starts", priority = Priority.High),
        description = "- on launch\n[ ] reproduce",
        subIssues = listOf("Find the cause"),
        files = listOf(DraftFile("1", "trace.txt"))
    )

    private fun capture(name: String, state: NewIssueState, dark: Boolean = false) = screenshot("new-$name") {
        TrackletTheme(dark = dark) { NewIssueContent(state, {}, {}, underStatusBar = true) }
    }

    @Test
    fun blank() = capture("empty", empty)

    @Test
    fun filledIn() = capture("written", written)

    @Test
    fun filledInDark() = capture("written-dark", written, dark = true)

    @Test
    fun refused() = capture("refused", written.copy(failure = Failure.Refused("This kind of file cannot be attached.")))

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("new-large") {
        LargeText {
            TrackletTheme(dark = false) { NewIssueContent(written, {}, {}, underStatusBar = true) }
        }
    }

    // TRK-291: the sheet and a refusal as a French phone shows them.
    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("fr", written.copy(failure = Failure.Refused(ATTACHMENT_REFUSED_KIND)))
    }

    // TRK-257: the Drafts page of a wide window.
    @Test
    fun draftsPage() = screenshot("drafts-1000", width = 1000, height = 320) {
        TrackletTheme { DraftsContent(DraftsState(written.toKept(), loading = false), {}, {}) }
    }

    @Test
    fun draftsEmpty() = screenshot("drafts-empty-1000", width = 1000, height = 320) {
        TrackletTheme { DraftsContent(DraftsState(null, loading = false), {}, {}) }
    }

    private fun NewIssueState.toKept() = KeptDraft(issue = issue, description = description)
}
