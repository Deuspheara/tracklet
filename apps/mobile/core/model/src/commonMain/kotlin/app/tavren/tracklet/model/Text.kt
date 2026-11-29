package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** What a line of rich text is. */
@Serializable
enum class LineKind {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Numbered,
    Todo,
    Done,
    Quote,
    Code,
    Divider,
    Image,
    Table,
    Toggle,
    Detail,
    Diagram
}

/** A run of text with one look. `mention` is a person's id. */
@Serializable
data class Span(
    val text: String,
    val bold: Boolean = false,
    val italic: Boolean = false,
    val code: Boolean = false,
    val strike: Boolean = false,
    val link: String? = null,
    val mention: String? = null
)

/** One line of a description or a comment, as the server writes them. */
@Serializable
data class Line(val kind: LineKind, val spans: List<Span> = emptyList(), val indent: Int = 0) {
    val text: String get() = spans.joinToString("") { it.text }
}

/** `words` typed as plain text: one paragraph per line. */
fun paragraphs(words: String): List<Line> = words.trimEnd().lines().map { line ->
    Line(LineKind.Paragraph, if (line.isEmpty()) emptyList() else listOf(Span(line)))
}
