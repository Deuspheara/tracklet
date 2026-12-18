/** The pieces a text is drawn in: single lines, and the runs of lines that make one thing. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.attachedFile

sealed interface TextBlock {
    data class Single(val line: Line, val number: Int) : TextBlock

    data class Code(val text: String) : TextBlock

    /** Rows of cells, the first being the header. */
    data class Table(val rows: List<List<List<Span>>>) : TextBlock

    data class Diagram(val source: String) : TextBlock

    /** A section that folds: its summary, and the lines inside it. */
    data class Toggle(val summary: Line, val inside: List<Line>) : TextBlock
}

/** The number each numbered line carries: lines at one depth count on until another kind breaks them. */
fun numbers(lines: List<Line>): List<Int> {
    val counts = mutableMapOf<Int, Int>()
    return lines.map { line ->
        if (line.kind == LineKind.Numbered) {
            counts.keys.filter { it > line.indent }.forEach(counts::remove)
            val next = (counts[line.indent] ?: 0) + 1
            counts[line.indent] = next
            next
        } else {
            counts.keys.filter { it >= line.indent }.forEach(counts::remove)
            0
        }
    }
}

/** The cells of a table's row: its spans, cut at each tab. */
fun cells(row: Line): List<List<Span>> {
    val cells = mutableListOf(mutableListOf<Span>())
    row.spans.forEach { span ->
        span.text.split('\t').forEachIndexed { index, piece ->
            if (index > 0) cells.add(mutableListOf())
            if (piece.isNotEmpty()) cells.last().add(span.copy(text = piece))
        }
    }
    return cells
}

fun blocks(lines: List<Line>): List<TextBlock> {
    val numbered = numbers(lines)
    val blocks = mutableListOf<TextBlock>()
    var index = 0

    /** The lines from `index` on that are of `kind`. */
    fun run(kind: LineKind) = lines.subList(index, lines.size).takeWhile { it.kind == kind }

    while (index < lines.size) {
        val line = lines[index]
        val taken = when (line.kind) {
            LineKind.Code -> run(line.kind).also { code ->
                blocks += TextBlock.Code(code.joinToString("\n") { it.text })
            }.size

            LineKind.Table -> run(line.kind).also { rows -> blocks += TextBlock.Table(rows.map(::cells)) }.size

            LineKind.Diagram -> run(line.kind).also { source ->
                blocks += TextBlock.Diagram(source.joinToString("\n") { it.text })
            }.size

            LineKind.Toggle -> {
                val inside = lines.subList(index + 1, lines.size).takeWhile { it.kind == LineKind.Detail }
                blocks += TextBlock.Toggle(line, inside)
                inside.size + 1
            }

            else -> {
                blocks += TextBlock.Single(line, numbered[index])
                1
            }
        }
        index += taken
    }
    return blocks
}

/** The attached file a line holds and nothing else: it is shown as a card rather than as words. */
fun loneFile(line: Line): String? {
    if (line.kind != LineKind.Paragraph) return null
    val said = line.spans.filter { it.text.isNotBlank() }
    val link = said.firstOrNull()?.link ?: return null
    return link.takeIf { attachedFile(link) != null && said.all { it.link == link } }
}

/** The share of the text's width a picture is asked to take: `#50` at the end of its link. */
fun widthOf(link: String?): Float = link?.substringAfter('#', "")?.toIntOrNull()?.coerceIn(10, 100)?.div(100f) ?: 1f
