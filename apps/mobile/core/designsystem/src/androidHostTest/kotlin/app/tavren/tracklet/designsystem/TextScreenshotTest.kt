package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import app.tavren.tracklet.model.BoxShape
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.DiagramBox
import app.tavren.tracklet.model.DiagramLine
import app.tavren.tracklet.model.DiagramPoint
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.presentation.TextMedia
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** A text with every kind of line there is. */
class TextScreenshotTest : ScreenshotSuite() {
    private fun line(kind: LineKind, text: String, indent: Int = 0) = Line(kind, listOf(Span(text)), indent)

    private val everyKind = listOf(
        line(LineKind.Heading1, "A first heading"),
        Line(
            LineKind.Paragraph,
            listOf(
                Span("Words in "),
                Span("bold", bold = true),
                Span(", "),
                Span("italic", italic = true),
                Span(", "),
                Span("struck", strike = true),
                Span(", "),
                Span("code", code = true),
                Span(", a "),
                Span("link", link = "https://tracklet.tavren.app"),
                Span(" and "),
                Span("@Grace", mention = "u:g")
            )
        ),
        line(LineKind.Heading2, "A second heading"),
        line(LineKind.Bullet, "A point"),
        line(LineKind.Bullet, "One inside it", indent = 1),
        line(LineKind.Numbered, "First"),
        line(LineKind.Numbered, "Second"),
        line(LineKind.Todo, "Still to do"),
        line(LineKind.Done, "Already done"),
        line(LineKind.Heading3, "A third heading"),
        line(LineKind.Quote, "Something someone said, long enough to wrap onto a second line of the phone."),
        line(LineKind.Code, "fn main() {"),
        line(LineKind.Code, "    println!(\"a line longer than the screen is wide, to be scrolled\");"),
        line(LineKind.Code, "}"),
        line(LineKind.Divider, ""),
        line(LineKind.Table, "Name\tOwner\tState"),
        line(LineKind.Table, "Inbox\tAda\tDone"),
        line(LineKind.Table, "A much longer name that wraps\tGrace\tTodo"),
        line(LineKind.Toggle, "A section that folds"),
        line(LineKind.Detail, "Not shown until opened"),
        Line(LineKind.Image, listOf(Span("a-picture.png", link = "attachment:a"))),
        line(LineKind.Diagram, "flowchart TD"),
        line(LineKind.Diagram, "A[Start] --> B{Ready?}")
    )

    private val drawn = Diagram(
        width = 140f,
        height = 150f,
        boxes = listOf(
            DiagramBox(35f, 0f, 70f, 30f, "Start", BoxShape.Round),
            DiagramBox(30f, 80f, 80f, 60f, "Ready?", BoxShape.Choice)
        ),
        lines = listOf(DiagramLine(listOf(DiagramPoint(70f, 30f), DiagramPoint(70f, 80f)), "go", arrow = true))
    )

    private val media = object : TextMedia {
        override suspend fun address(link: String): String? = null

        override suspend fun diagram(source: String): Diagram = drawn
    }

    private fun capture(name: String, dark: Boolean) = screenshot(name, height = 1500) {
        TrackletTheme(dark = dark) {
            Screen {
                CompositionLocalProvider(LocalTextMedia provides media) {
                    RichText(everyKind, Modifier.padding(Space.screen))
                }
            }
        }
    }

    @Test
    fun light() = capture("text", dark = false)

    @Test
    fun dark() = capture("text-dark", dark = true)
}
