package app.tavren.tracklet.feature.issues.list

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.issue
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.selection.ListSelection
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

class MyIssuesScreenshotTest : ScreenshotSuite() {
    private val grace = Person("g", "Grace Okafor", "#c97c3d", isAgent = false)

    private fun row(number: Int, title: String, status: StateKind, priority: Priority, waiting: Boolean = false) =
        IssueRowState("$number", "ENG-$number", title, status, status.name, priority, grace, waiting)

    private val listed = IssueListState(
        sections = listOf(
            IssueSection(
                "In Progress",
                listOf(
                    row(198, "Investigate empty states", StateKind.Started, Priority.Urgent),
                    row(
                        204,
                        "A title far too long to fit on one line of a phone, which is cut",
                        StateKind.Started,
                        Priority.High
                    )
                )
            ),
            IssueSection(
                "Todo",
                listOf(
                    row(231, "Review the phone inbox", StateKind.Todo, Priority.Medium, waiting = true),
                    row(232, "Name the release", StateKind.Todo, Priority.None)
                )
            )
        ),
        loading = false,
        directory = names.copy(
            labels = listOf(Label("l", "infra", "#5f64d5")),
            projects = listOf(Project("p", "Project Atlas", "#4cb782"))
        )
    )

    private fun capture(name: String, state: IssueListState, dark: Boolean = false) = screenshot("my-issues-$name") {
        TrackletTheme(dark = dark) { MyIssuesContent(state, IssueListActions()) }
    }

    @Test
    fun list() = capture("list", listed)

    @Test
    fun listDark() = capture("list-dark", listed, dark = true)

    @Test
    fun created() = capture("created", listed.copy(filter = app.tavren.tracklet.model.MyIssuesFilter.Created))

    @Test
    fun loading() = capture("loading", IssueListState())

    @Test
    fun empty() = capture("empty", IssueListState(loading = false))

    @Test
    fun unreachable() = capture("unreachable", IssueListState(loading = false, failure = Failure.Unreachable))

    @Test
    fun filtered() = capture(
        "filtered",
        listed.copy(choice = ListChoice(filter = IssueFilter(priorities = setOf(Priority.Urgent))))
    )

    @Test
    fun nothingMatches() = capture(
        "no-match",
        IssueListState(
            loading = false,
            choice = ListChoice(filter = IssueFilter(statuses = setOf(StateKind.Done), labelIds = setOf("l")))
        )
    )

    @Test
    fun display() = capture("display", listed.copy(overlay = ListOverlay.Display))

    @Test
    fun filter() = capture(
        "filter",
        listed.copy(
            overlay = ListOverlay.Filter,
            choice = ListChoice(filter = IssueFilter(statuses = setOf(StateKind.Started)))
        )
    )

    @Test
    fun actions() = capture(
        "actions",
        listed.copy(overlay = ListOverlay.Actions("198"), acting = issue("198", "doing"))
    )

    /** TRK-218: with a keyboard or a mouse on a wide window, rows chosen with x or Ctrl-click and the bulk bar. */
    @Test
    fun selectedWide() = screenshot("my-issues-selected-1280", width = 1280, height = 800) {
        TrackletTheme(dark = false) {
            MyIssuesContent(
                listed.copy(cursor = "204", selection = ListSelection(setOf("198", "231"))),
                IssueListActions()
            )
        }
    }

    /** A narrow list pane with issues selected: the bulk bar scrolls rather than breaking its words. */
    @Test
    fun selectedNarrow() = screenshot("my-issues-selected-420", width = 420, height = 700) {
        TrackletTheme(dark = false) {
            MyIssuesContent(listed.copy(selection = ListSelection(setOf("198", "231"))), IssueListActions())
        }
    }

    @Test
    fun french() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("fr", listed.copy(choice = ListChoice(filter = IssueFilter(priorities = setOf(Priority.Urgent)))))
    }

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("my-issues-large") {
        LargeText {
            TrackletTheme(dark = false) { MyIssuesContent(listed, IssueListActions()) }
        }
    }

    /** TRK-231: a tablet's list pane, its rows dense and rounded, with the cursor and a selection. */
    private fun tablet(name: String, dark: Boolean, look: Look = Look.Material) =
        screenshot(name, width = 600, height = 560) {
            TrackletTheme(dark = dark) {
                CompositionLocalProvider(LocalLook provides look) {
                    MyIssuesContent(
                        listed.copy(cursor = "204", selection = ListSelection(setOf("198"))),
                        IssueListActions()
                    )
                }
            }
        }

    @Test
    fun tabletList() = tablet("my-issues-m3-list", dark = false)

    @Test
    fun tabletListDark() = tablet("my-issues-m3-list-dark", dark = true)

    /** TRK-223: a laptop's list, as dense but at the desktop app's 40. */
    @Test
    fun laptopList() = tablet("my-issues-desktop-list-dark", dark = true, look = Look.Desktop)

    /** TRK-264: a laptop's whole page, with its bars, heading bands and what a row says at its end. */
    @Test
    fun laptopPage() = screenshot("my-issues-desktop-page-dark", width = 1366, height = 520) {
        val facts = listed.sections.map { section ->
            section.copy(
                stateIds = listOf(section.name),
                rows = section.rows.map {
                    it.copy(
                        labels = listOf(Label("l", "infra", "#5f64d5")),
                        project = Project("p", "Project Atlas", "#4cb782"),
                        dueOn = 20_800
                    )
                }
            )
        }
        TrackletTheme(dark = true) {
            CompositionLocalProvider(LocalLook provides Look.Desktop, LocalNotifications provides {}) {
                MyIssuesContent(listed.copy(sections = facts, cursor = "198"), IssueListActions())
            }
        }
    }
}
