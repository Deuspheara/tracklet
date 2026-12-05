package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class LinkPreviewsTest {
    private fun line(vararg spans: Span, kind: LineKind = LineKind.Paragraph) = Line(kind, spans.toList())

    @Test
    fun onlyTheAllowListedProvidersMayHaveAPreview() {
        assertTrue(mayPreview("https://www.figma.com/file/abc"))
        assertTrue(mayPreview("http://YouTu.be/x"))
        assertFalse(mayPreview("https://example.com/a"))
        assertFalse(mayPreview("ftp://figma.com/a"))
        assertFalse(mayPreview("https://ada:secret@figma.com/a"))
        assertFalse(mayPreview("https://figma.com:8443/a"))
        assertFalse(mayPreview("https://figma.com/" + "a".repeat(2000)))
        assertFalse(mayPreview("https://figma.com.evil.test/a"))
    }

    @Test
    fun linksAreFoundInLinksAndInWordsButNotInCode() {
        val lines = listOf(
            line(Span("see https://loom.com/share/1, and"), Span("this", link = "https://miro.com/app/board/2#top")),
            line(Span("https://vimeo.com/3", code = true)),
            line(Span("https://vimeo.com/4"), kind = LineKind.Code),
            line(Span("again https://loom.com/share/1 and https://example.com/5"))
        )

        assertEquals(listOf("https://loom.com/share/1", "https://miro.com/app/board/2"), previewLinks(lines))
    }

    @Test
    fun aTextHasAtMostFourCards() {
        val lines = (1..6).map { line(Span("https://youtu.be/$it")) }

        assertEquals((1..4).map { "https://youtu.be/$it" }, previewLinks(lines))
    }
}
