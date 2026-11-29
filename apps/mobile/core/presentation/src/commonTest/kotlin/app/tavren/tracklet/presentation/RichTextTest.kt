package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import kotlin.test.Test
import kotlin.test.assertEquals

class RichTextTest {
    private fun numbered(indent: Int = 0) = Line(LineKind.Numbered, indent = indent)

    @Test
    fun numberedLinesCountOnUntilSomethingElseBreaksThem() {
        val lines = listOf(
            numbered(),
            numbered(),
            numbered(indent = 1),
            numbered(indent = 1),
            numbered(),
            Line(LineKind.Bullet, indent = 1),
            numbered(),
            Line(LineKind.Paragraph),
            numbered()
        )

        assertEquals(listOf(1, 2, 1, 2, 3, 0, 4, 0, 1), numbers(lines))
    }

    private fun line(kind: LineKind, text: String = "") = Line(kind, listOf(Span(text)))

    @Test
    fun runsOfLinesMakeOneThing() {
        val blocks = blocks(
            listOf(
                line(LineKind.Code, "a"),
                line(LineKind.Code, "b"),
                line(LineKind.Diagram, "flowchart TD"),
                line(LineKind.Diagram, "a-->b"),
                line(LineKind.Toggle, "More"),
                line(LineKind.Detail, "hidden"),
                line(LineKind.Detail, "too"),
                line(LineKind.Paragraph, "after")
            )
        )

        assertEquals(TextBlock.Code("a\nb"), blocks[0])
        assertEquals(TextBlock.Diagram("flowchart TD\na-->b"), blocks[1])
        val toggle = blocks[2] as TextBlock.Toggle
        assertEquals(listOf("hidden", "too"), toggle.inside.map { it.text })
        assertEquals(4, blocks.size)
    }

    @Test
    fun aRowIsCutIntoCellsAtItsTabsKeepingEachPiecesLook() {
        val row = Line(LineKind.Table, listOf(Span("Name\tStatus", bold = true), Span(" of it\t\tlast")))

        assertEquals(
            listOf(
                listOf(Span("Name", bold = true)),
                listOf(Span("Status", bold = true), Span(" of it")),
                emptyList(),
                listOf(Span("last"))
            ),
            cells(row)
        )
    }

    @Test
    fun aPictureTakesTheShareOfTheWidthItsLinkAsks() {
        assertEquals(0.5f, widthOf("attachment:a#50"))
        assertEquals(1f, widthOf("attachment:a"))
        assertEquals(0.1f, widthOf("attachment:a#1"))
    }
}
