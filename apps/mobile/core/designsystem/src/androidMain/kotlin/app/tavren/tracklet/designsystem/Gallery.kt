package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.IssueRowState

/**
 * Every component of the design system with sample content, for looking at them side by side and
 * for the screenshot tests of both systems.
 */
@Composable
fun Gallery() {
    val ada = Person("a", "Ada Moreau", "#5b6ee1", isAgent = false)
    val agent = Person("c", "Claude", "#c2410c", isAgent = true)
    Heading("Glyphs and people")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.md)) {
        StateKind.entries.forEach { StatusGlyph(it, it.name) }
        Priority.entries.forEach { PriorityGlyph(it) }
        Avatar(ada)
        Avatar(agent)
        AppMark(Space.xxl)
    }
    Heading("Companions and project marks")
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.md)
    ) {
        Companions.characters.forEachIndexed { index, character ->
            CompanionAvatar(
                AvatarLook(character, Companions.faces[index]),
                Companions.swatches[index],
                false,
                character,
                size = 40.dp
            )
        }
        CompanionAvatar(AvatarLook("robot", "visor"), "#c2410c", true, "Claude", size = 40.dp)
        Companions.icons.forEachIndexed { index, icon ->
            ProjectMark(icon, Companions.swatches[index % Companions.swatches.size], size = 40.dp)
        }
    }
    Heading("Actions")
    ScreenActions(primary = ScreenAction("New issue", {}, TrackletIcons.Compose), menu = listOf())
    CircleButton(TrackletIcons.Back, "Back", {})
    PrimaryButton("Continue with email", {})
    PrimaryButton("Working", {}, enabled = false)
    SecondaryButton("Open mail app", {})
    WordButton("Resend code", {})
    CapsuleChoice(listOf(1 to "Assigned", 2 to "Created", 3 to "Subscribed"), selected = 1, onSelect = {})
    Heading("Fields")
    FormField("", {}, "Email address")
    FormField("ada@demo.test", {}, "Email address")
    CodeField("123", {}, remember { FocusRequester() })
    CodeField("", {}, remember { FocusRequester() }, refused = true)
    Heading("Chips")
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        Chip("Status", {}, "In Progress") { StatusGlyph(StateKind.Started, "") }
        Chip("Assignee", {}, "Assign", quiet = true)
        Chip("Label", {}, "2 labels") { Dot("#16a34a") }
    }
    Heading("Rows")
    SectionHeader("In Progress", onAdd = {})
    IssueRow(
        IssueRowState(
            "1",
            "ENG-12",
            "Fix the thing that breaks",
            StateKind.Started,
            "In Progress",
            Priority.Urgent,
            ada
        ),
        showAssignee = true,
        onClick = {}
    )
    IssueRow(
        IssueRowState("2", "", "A draft not sent yet", StateKind.Todo, "Todo", Priority.None, null, waiting = true),
        showAssignee = true,
        onClick = {}
    )
    PickerRow("In Progress", selected = true, onClick = {}, leading = { StatusGlyph(StateKind.Started, "") })
    Heading("Text")
    RichText(
        listOf(
            Line(LineKind.Heading2, listOf(Span("Plan"))),
            Line(
                LineKind.Paragraph,
                listOf(Span("Plain, "), Span("bold", bold = true), Span(" and "), Span("code", code = true))
            ),
            Line(LineKind.Bullet, listOf(Span("A point"))),
            Line(LineKind.Numbered, listOf(Span("A step"))),
            Line(LineKind.Done, listOf(Span("Finished"))),
            Line(LineKind.Todo, listOf(Span("To do"))),
            Line(LineKind.Quote, listOf(Span("Quoted"))),
            Line(LineKind.Code, listOf(Span("let x = 1;")))
        )
    )
    Heading("Feedback")
    Toast("Your comment was not sent. Cannot reach the server.")
}

@Composable
private fun Heading(words: String) {
    Text(words, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
}
