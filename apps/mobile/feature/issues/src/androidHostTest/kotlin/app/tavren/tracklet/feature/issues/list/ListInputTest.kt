package app.tavren.tracklet.feature.issues.list

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.rightClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.test.withKeyDown
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertEquals
import org.robolectric.annotation.Config

/** A list's keys and mouse, pressed and clicked as a keyboard and a mouse do (TRK-218). */
@OptIn(ExperimentalTestApi::class)
@Config(qualifiers = "+keysexposed-qwerty")
class ListInputTest : ScreenshotSuite() {
    private val ada = Person("a", "Ada", "#c97c3d", isAgent = false)

    private val state = IssueListState(
        sections = listOf(
            IssueSection(
                "Todo",
                listOf(
                    IssueRowState("1", "ENG-1", "First", StateKind.Todo, "Todo", Priority.None, ada, false),
                    IssueRowState("2", "ENG-2", "Second", StateKind.Todo, "Todo", Priority.None, ada, false)
                )
            )
        ),
        loading = false
    )

    private val did = mutableListOf<String>()

    private val actions = IssueListActions(
        open = { did += "open $it" },
        key = { command ->
            did += command.name
            if (command == Command.OpenIssue) ListKey.Open("2") else ListKey.Done
        },
        click = { id, shift, primary ->
            did += "click $id shift=$shift primary=$primary"
            true
        },
        menu = { did += "menu $it" }
    )

    @Test
    fun keysReachTheListAsTheDesktopNamesThem() = runComposeUiTest {
        setContent { TrackletTheme(dark = false) { MyIssuesContent(state, actions) } }
        waitForIdle()

        onRoot().performKeyInput {
            pressKey(Key.J)
            pressKey(Key.DirectionDown)
            pressKey(Key.X)
            withKeyDown(Key.ShiftLeft) { pressKey(Key.DirectionUp) }
            withKeyDown(Key.CtrlLeft) { pressKey(Key.A) }
            pressKey(Key.S)
            withKeyDown(Key.ShiftLeft) { pressKey(Key.Slash) }
            pressKey(Key.Enter)
            pressKey(Key.Escape)
        }

        assertEquals(
            listOf(
                "SelectNext",
                "SelectNext",
                "ToggleSelect",
                "ExtendSelectionUp",
                "SelectAll",
                "PickStatus",
                "OpenHelp",
                "OpenIssue",
                "open 2",
                "ClearSelection"
            ),
            did
        )
    }

    @Test
    fun theSecondaryButtonOpensTheMenuAndModifiedClicksSelect() = runComposeUiTest {
        setContent { TrackletTheme(dark = false) { MyIssuesContent(state, actions) } }
        waitForIdle()

        onNodeWithText("First").performMouseInput { rightClick(center) }
        onRoot().performKeyInput { keyDown(Key.CtrlLeft) }
        onNodeWithText("Second").performMouseInput { click(center) }
        onRoot().performKeyInput { keyUp(Key.CtrlLeft) }
        onNodeWithText("First").performMouseInput { click(center) }

        assertEquals(listOf("menu 1", "click 2 shift=false primary=true", "open 1"), did)
    }
}
