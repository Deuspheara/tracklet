package app.tavren.tracklet.feature.issues.list

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.BoardColumn
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.boardColumns
import app.tavren.tracklet.presentation.selection.ListSelection
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-245: the board of a list, in a tablet's look and a laptop's, with lanes and a folded column. */
class BoardScreenshotTest : ScreenshotSuite() {
    private val grace = Person("g", "Grace Okafor", "#c97c3d", isAgent = false)
    private val sam = Person("s", "Sam Lee", "#5f64d5", isAgent = false)

    private fun row(n: Int, title: String, status: StateKind, priority: Priority, who: Person? = grace) = IssueRowState(
        "$n",
        "ENG-$n",
        title,
        status,
        status.name.replace("Started", "In Progress"),
        priority,
        who,
        project = Project("p", "Project Atlas", "#4cb782"),
        dueOn = 20_800L.takeIf { n % 2 == 0 }
    )

    private val sections = listOf(
        IssueSection(
            "Todo",
            listOf(
                row(231, "Review the phone inbox", StateKind.Todo, Priority.Medium),
                row(232, "Name the release", StateKind.Todo, Priority.None, sam),
                row(
                    233,
                    "A title far too long to fit on one line of a card, which is cut after three",
                    StateKind.Todo,
                    Priority.Low
                )
            )
        ),
        IssueSection(
            "In Progress",
            listOf(
                row(198, "Investigate empty states", StateKind.Started, Priority.Urgent),
                row(204, "Popovers for the filters", StateKind.Started, Priority.High, sam)
            )
        ),
        IssueSection("Done", listOf(row(190, "Dense rows", StateKind.Done, Priority.Low)))
    )

    private val listed = IssueListState(
        title = "Engineering",
        sections = sections,
        loading = false,
        directory = names,
        choice = ListChoice(ListView(layout = ListLayout.Board)),
        cursor = "204",
        selection = ListSelection(),
        // A column no issue is in yet, which a card can be put in.
        columns = boardColumns(sections) + BoardColumn("Canceled", "Canceled", emptyList())
    )

    @Composable
    private fun Board(look: Look, dark: Boolean, state: IssueListState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) {
                Screen { IssueListBody(state, IssueListActions()) }
            }
        }
    }

    @Test
    fun tablet() = screenshot("board-m3-1000", width = 1000, height = 560) { Board(Look.Material, false, listed) }

    @Test
    fun laptop() = screenshot("board-1366", width = 1366, height = 560) { Board(Look.Desktop, true, listed) }

    @Test
    fun lanes() = screenshot("board-lanes-1366", width = 1366, height = 640) {
        Board(
            Look.Desktop,
            false,
            listed.copy(choice = ListChoice(ListView(layout = ListLayout.Board, lanes = Grouping.Priority)))
        )
    }

    @Test
    fun phoneKeepsItsList() = screenshot("board-phone-list", width = 360, height = 640) {
        Board(Look.Phone, false, listed)
    }
}
