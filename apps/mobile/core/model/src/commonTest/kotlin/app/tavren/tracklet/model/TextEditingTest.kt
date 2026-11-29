package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals

/** A text edited on the phone loses nothing it was not asked to lose. */
class TextEditingTest {
    private fun line(kind: LineKind, vararg spans: Span, indent: Int = 0) = Line(kind, spans.toList(), indent)

    private fun plain(text: String, kind: LineKind = LineKind.Paragraph) = line(kind, Span(text))

    /** Every kind of line and every look, as the web app may write them. */
    private val rich = listOf(
        plain("A title", LineKind.Heading1),
        plain("Smaller", LineKind.Heading2),
        plain("Smallest", LineKind.Heading3),
        line(
            LineKind.Paragraph,
            Span("Read "),
            Span("this", bold = true),
            Span(" and "),
            Span("that", italic = true, strike = true),
            Span(" in "),
            Span("the docs", link = "https://example.test"),
            Span(" with "),
            Span("@Ada", mention = "u:ada"),
            Span(" using "),
            Span("x()", code = true)
        ),
        plain("A point", LineKind.Bullet),
        line(LineKind.Bullet, Span("Nested", bold = true), indent = 2),
        plain("First", LineKind.Numbered),
        plain("To do", LineKind.Todo),
        plain("Done", LineKind.Done),
        plain("Said", LineKind.Quote),
        plain("    indented code", LineKind.Code),
        plain("# not a heading in code", LineKind.Code),
        Line(LineKind.Paragraph),
        Line(LineKind.Divider),
        line(LineKind.Image, Span("shot.png", link = "attachment:0b6e0a52-3f4e-4c1a-9d2b-1f6a7c8d9e01#50")),
        plain("Name\tOwner", LineKind.Table),
        plain("More", LineKind.Toggle),
        plain("Inside", LineKind.Detail),
        plain("flowchart TD", LineKind.Diagram),
        plain("# a paragraph that begins like a heading"),
        plain("- and one like a point")
    )

    @Test
    fun aTextLeftAsItWasIsTheSameText() {
        assertEquals(rich, rewrite(rich, rich.asDraft()))
    }

    @Test
    fun changingOneLineLeavesEveryOtherAsItWas() {
        rich.indices.filter { rich[it].text.isNotEmpty() }.forEach { changed ->
            val lines = rich.asDraft().split('\n').toMutableList()
            lines[changed] = lines[changed] + "!"

            val result = rewrite(rich, lines.joinToString("\n"))

            assertEquals(rich.size, result.size, "line $changed")
            rich.indices.filter { it != changed }.forEach { assertEquals(rich[it], result[it], "line $it") }
            assertEquals(rich[changed].kind, result[changed].kind, "line $changed")
            assertEquals(rich[changed].indent, result[changed].indent, "line $changed")
            assertEquals(rich[changed].text + "!", result[changed].text, "line $changed")
        }
    }

    @Test
    fun theLookOfUntouchedWordsStays() {
        val old = listOf(rich[3])
        val draft = old.asDraft().replace("Read ", "Please read ").replace("x()", "y()")

        val spans = rewrite(old, draft).single().spans

        assertEquals(
            listOf(Span("this", bold = true), Span("the docs", link = "https://example.test")),
            spans.filter { it.bold || it.link != null }
        )
        assertEquals("u:ada", spans.single { it.text == "@Ada" }.mention)
        assertEquals(Span("y()", code = true), spans.last())
    }

    @Test
    fun wordsTypedInsideALookTakeIt() {
        val old = listOf(line(LineKind.Paragraph, Span("bold", bold = true), Span(" not")))

        assertEquals(
            listOf(Span("bolder", bold = true), Span(" not")),
            rewrite(old, "bolder not").single().spans
        )
    }

    @Test
    fun wordsTypedAfterALinkAreNotPartOfIt() {
        val old = listOf(line(LineKind.Paragraph, Span("docs", link = "https://example.test")))

        assertEquals(
            listOf(Span("docs", link = "https://example.test"), Span(" here")),
            rewrite(old, "docs here").single().spans
        )
    }

    @Test
    fun aNameCutIntoNamesNobody() {
        val old = listOf(line(LineKind.Paragraph, Span("@Ada", mention = "u:ada")))

        assertEquals(listOf(Span("@Ad")), rewrite(old, "@Ad").single().spans)
    }

    @Test
    fun linesAreAddedAndRemovedAroundWhatStays() {
        val old = listOf(plain("one"), line(LineKind.Bullet, Span("two", bold = true)), plain("three"))

        val added = rewrite(old, "zero\none\n- two\nand a half\nthree")
        val removed = rewrite(old, "one\nthree")

        assertEquals(listOf(plain("zero"), old[0], old[1], plain("and a half"), old[2]), added)
        assertEquals(listOf(old[0], old[2]), removed)
    }

    @Test
    fun marksTypedAskForTheirKind() {
        val typed = "# Title\n## Part\n- point\n  - inside\n1. first\n[ ] task\n[x] done\n> said\n---"

        assertEquals(
            listOf(
                LineKind.Heading1,
                LineKind.Heading2,
                LineKind.Bullet,
                LineKind.Bullet,
                LineKind.Numbered,
                LineKind.Todo,
                LineKind.Done,
                LineKind.Quote,
                LineKind.Divider
            ),
            rewrite(emptyList(), typed).map { it.kind }
        )
        assertEquals(1, rewrite(emptyList(), typed)[3].indent)
    }

    @Test
    fun aTaskIsTickedByItsMarkAndKeepsItsWords() {
        val old = listOf(line(LineKind.Todo, Span("Ship "), Span("it", bold = true)))

        assertEquals(
            listOf(old.single().copy(kind = LineKind.Done)),
            rewrite(old, "[x] Ship it")
        )
    }

    @Test
    fun aMarkTypedBeforeAParagraphMakesItThatKind() {
        val old = listOf(plain("milk"))

        assertEquals(listOf(plain("milk", LineKind.Bullet)), rewrite(old, "- milk"))
    }

    @Test
    fun aParagraphThatBeginsLikeAMarkStaysOneWhenEdited() {
        val old = listOf(plain("# of users"))

        assertEquals(listOf(plain("# of users online")), rewrite(old, "# of users online"))
    }

    @Test
    fun clearingTheTextLeavesNone() {
        assertEquals(emptyList(), rewrite(rich, "  \n "))
    }

    @Test
    fun anEmojiIsNeverCutInTwo() {
        val old = listOf(plain("go 😀"))

        assertEquals("go 😁", rewrite(old, "go 😁").single().text)
    }

    @Test
    fun namesTypedBecomeMentionsWhereTheyArePlainWords() {
        val ada = Mention("Ada Lovelace", "ada")
        val al = Mention("Ada", "other")
        val lines = listOf(
            line(LineKind.Paragraph, Span("ask @Ada Lovelace and @Ada", bold = true)),
            plain("@Ada", LineKind.Code),
            line(LineKind.Paragraph, Span("@Ada", code = true))
        )

        val said = mentioning(lines, listOf(al, ada))

        assertEquals(
            listOf(
                Span("ask ", bold = true),
                Span("@Ada Lovelace", bold = true, mention = "u:ada"),
                Span(" and ", bold = true),
                Span("@Ada", bold = true, mention = "u:other")
            ),
            said[0].spans
        )
        assertEquals(lines.drop(1), said.drop(1))
    }
}
