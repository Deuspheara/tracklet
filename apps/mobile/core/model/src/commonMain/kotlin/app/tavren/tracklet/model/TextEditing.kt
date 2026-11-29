/**
 * Editing rich text as plain text without losing what plain text cannot say.
 *
 * The text is shown one line of the editor per line of the text, each beginning with a short mark
 * of its kind. Coming back, a line left as it was is the very line it was; a changed line keeps
 * the look of what was not touched; only what is new is read from the marks.
 */
package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** Someone named in a text: `@Name` in what is typed stands for this person. */
@Serializable
data class Mention(val name: String, val userId: String) {
    val written: String get() = "@$name"
    val target: String get() = "u:$userId"
}

private const val INDENT = "  "

/** How a line of each kind begins in the editor. A paragraph begins with nothing. */
private fun mark(kind: LineKind): String = when (kind) {
    LineKind.Paragraph -> ""
    LineKind.Heading1 -> "# "
    LineKind.Heading2 -> "## "
    LineKind.Heading3 -> "### "
    LineKind.Bullet -> "- "
    LineKind.Numbered -> "1. "
    LineKind.Todo -> "[ ] "
    LineKind.Done -> "[x] "
    LineKind.Quote -> "> "
    LineKind.Code -> "` "
    LineKind.Divider -> "---"
    LineKind.Image -> "! "
    LineKind.Table -> "| "
    LineKind.Toggle -> ">> "
    LineKind.Detail -> ".. "
    LineKind.Diagram -> "~ "
}

/** The kinds a typed mark may ask for, longest mark first so that `## ` is not read as `# `. */
private val marked = LineKind.entries.filter { it != LineKind.Paragraph }.sortedByDescending { mark(it).length }

/** The mark a line of `kind` would be begun with, as the format bar writes it. */
fun editorMark(kind: LineKind): String = mark(kind)

/** The line as the editor shows it. */
fun Line.asDraft(): String = INDENT.repeat(indent) + mark(kind) + text

/** The whole text as the editor shows it. */
fun List<Line>.asDraft(): String = joinToString("\n") { it.asDraft() }

/** What a typed line asks for, taken on its own. */
private fun parsed(typed: String): Line {
    var rest = typed
    var indent = 0
    while (rest.startsWith(INDENT)) {
        rest = rest.removePrefix(INDENT)
        indent += 1
    }
    val kind = marked.firstOrNull { rest.startsWith(mark(it)) } ?: LineKind.Paragraph
    val words = rest.removePrefix(mark(kind))
    // Only list items are nested; spaces before anything else are part of its words.
    val nests = kind in setOf(LineKind.Bullet, LineKind.Numbered, LineKind.Todo, LineKind.Done)
    val said = if (nests || indent == 0) words else INDENT.repeat(indent) + words
    return Line(kind, if (said.isEmpty()) emptyList() else listOf(Span(said)), if (nests) indent else 0)
}

private fun Span.sameLook(other: Span) = copy(text = "") == other.copy(text = "")

/** Neighbours that look alike are one span. */
private fun merged(spans: List<Span>): List<Span> = spans.fold(emptyList()) { done, span ->
    val last = done.lastOrNull()
    when {
        span.text.isEmpty() -> done
        last != null && last.sameLook(span) -> done.dropLast(1) + last.copy(text = last.text + span.text)
        else -> done + span
    }
}

/** Past this many pairs of characters, only the unchanged beginning and end of a line are matched. */
private const val COMPARED_MAX = 4_000_000

/** For each character of `new`, where it stood in `old`, or -1 for one that is new. */
private fun origins(old: String, new: String): IntArray {
    val from = IntArray(new.length) { -1 }
    val head = old.commonPrefixWith(new).length
    val tail = old.commonSuffixWith(new).length.coerceAtMost(minOf(old.length, new.length) - head)
    repeat(head) { from[it] = it }
    repeat(tail) { from[new.length - 1 - it] = old.length - 1 - it }
    val wide = old.length - head - tail
    val long = new.length - head - tail
    if (wide == 0 || long == 0 || wide.toLong() * long > COMPARED_MAX) return from
    // The longest run of characters, in order, that both middles hold.
    val longest = Array(wide + 1) { IntArray(long + 1) }
    for (i in wide - 1 downTo 0) {
        for (j in long - 1 downTo 0) {
            longest[i][j] = if (old[head + i] == new[head + j]) {
                longest[i + 1][j + 1] + 1
            } else {
                maxOf(longest[i + 1][j], longest[i][j + 1])
            }
        }
    }
    var i = 0
    var j = 0
    while (i < wide && j < long) {
        when {
            old[head + i] == new[head + j] -> from[head + j++] = head + i++
            longest[i + 1][j] >= longest[i][j + 1] -> i += 1
            else -> j += 1
        }
    }
    return from
}

/** `spans`, which spell `old`, once they spell `new`. */
private fun retyped(spans: List<Span>, new: String): List<Span> {
    val old = spans.joinToString("") { it.text }
    if (old == new) return spans
    if (spans.isEmpty()) return merged(listOf(Span(new)))
    // The span each old character belongs to.
    val owner = spans.flatMapIndexed { index, span -> List(span.text.length) { index } }
    val from = origins(old, new)
    // A mention names its person only while it is whole.
    val whole = spans.indices.filter { index ->
        val first = owner.indexOf(index)
        val at = from.indexOf(first)
        at >= 0 && spans[index].text.indices.all { from.getOrNull(at + it) == first + it }
    }.toSet()
    val looks = Array(new.length) { Span("") }
    var at = 0
    // The old character the last kept one was.
    var last = -1
    while (at < new.length) {
        if (from[at] >= 0) {
            val index = owner[from[at]]
            looks[at] = spans[index].copy(text = "", mention = spans[index].mention.takeIf { index in whole })
            last = from[at]
            at += 1
        } else {
            var end = at
            while (end < new.length && from[end] < 0) end += 1
            val next = if (end < new.length) from[end] else old.length
            val look = typedLook(spans, owner, last, next)
            while (at < end) looks[at++] = look
        }
    }
    return merged(new.indices.map { looks[it].copy(text = new[it].toString()) })
}

/**
 * The look of words typed between the old characters `before` and `after`. Words typed in place of
 * others look as those did, added words as what they follow. A link is carried on only when typed
 * inside it, and nothing typed is a mention.
 */
private fun typedLook(spans: List<Span>, owner: List<Int>, before: Int, after: Int): Span {
    val replaced = after > before + 1
    val model = when {
        replaced -> spans[owner[before + 1]]
        before >= 0 -> spans[owner[before]]
        else -> return Span("")
    }
    val inside = before >= 0 && after < owner.size && owner[before] == owner[after]
    return model.copy(text = "", mention = null, link = model.link.takeIf { inside })
}

/** `old` as the person left it, `typed`. */
private fun edited(old: Line, typed: String): Line {
    val kept = INDENT.repeat(old.indent) + mark(old.kind)
    val asked = parsed(typed)
    // The line still begins as it did: its kind stays, whatever its words look like. A paragraph
    // begins with nothing, so a mark typed before one asks for another kind, unless the paragraph
    // itself began with those characters.
    val stays = typed.startsWith(kept) &&
        (kept.isNotEmpty() || asked.kind == LineKind.Paragraph || old.text.startsWith(mark(asked.kind)))
    if (stays) return old.copy(spans = retyped(old.spans, typed.removePrefix(kept)))
    return asked.copy(spans = retyped(old.spans, asked.text))
}

/** How alike two lines of the editor are: how many characters of the second the first holds, in order. */
private fun likeness(one: String, other: String): Int = origins(one, other).count { it >= 0 }

/** For each line of `new`, the index in `old` of the same line, where the order allows. */
private fun unchanged(old: List<String>, new: List<String>): Map<Int, Int> {
    val longest = Array(old.size + 1) { IntArray(new.size + 1) }
    for (i in old.indices.reversed()) {
        for (j in new.indices.reversed()) {
            longest[i][j] = if (old[i] == new[j]) {
                longest[i + 1][j + 1] + 1
            } else {
                maxOf(longest[i + 1][j], longest[i][j + 1])
            }
        }
    }
    val same = mutableMapOf<Int, Int>()
    var i = 0
    var j = 0
    while (i < old.size && j < new.size) {
        when {
            old[i] == new[j] -> same[j++] = i++
            longest[i + 1][j] >= longest[i][j + 1] -> i += 1
            else -> j += 1
        }
    }
    return same
}

/** The text once `old`, shown in the editor, has been left as `draft`. */
fun rewrite(old: List<Line>, draft: String): List<Line> {
    if (draft == old.asDraft()) return old
    if (draft.isBlank()) return emptyList()
    val before = old.map { it.asDraft() }
    val after = draft.trimEnd('\n').split('\n')
    val same = unchanged(before, after)
    val result = mutableListOf<Line>()
    // The first old line not yet used or passed.
    var next = 0
    after.forEachIndexed { index, typed ->
        val kept = same[index]
        if (kept != null) {
            result += old[kept]
            next = kept + 1
        } else {
            // A changed line is made from the old one most like it, among those standing between
            // the unchanged lines around it. One line changed in the place of one is that line.
            val until = same.filterKeys { it > index }.values.minOrNull() ?: old.size
            val between = next until until
            val from = between.maxByOrNull { likeness(before[it], typed) }
            val alone = between.count() == 1 && (index + 1 == after.size || index + 1 in same) &&
                (index == 0 || index - 1 in same)
            val alike = from?.takeIf { alone || likeness(before[it], typed) * 2 > typed.length }
            if (alike != null) {
                result += edited(old[alike], typed)
                next = alike + 1
            } else {
                result += parsed(typed)
            }
        }
    }
    return result
}

/** `lines` with each `@Name` of `mentions` that is plain words made to name its person. */
fun mentioning(lines: List<Line>, mentions: List<Mention>): List<Line> {
    // The longest name first, so that "@Ada Lovelace" is not read as "@Ada".
    val known = mentions.distinct().sortedByDescending { it.name.length }
    if (known.isEmpty()) return lines
    fun named(span: Span): List<Span> {
        if (span.mention != null || span.code || span.link != null) return listOf(span)
        for (mention in known) {
            val at = span.text.indexOf(mention.written)
            if (at >= 0) {
                val before = span.copy(text = span.text.substring(0, at))
                val after = span.copy(text = span.text.substring(at + mention.written.length))
                val said = span.copy(text = mention.written, mention = mention.target)
                return named(before) + said + named(after)
            }
        }
        return listOf(span)
    }
    return lines.map { line ->
        if (line.kind == LineKind.Code || line.kind == LineKind.Diagram) {
            line
        } else {
            line.copy(spans = line.spans.flatMap(::named).filter { it.text.isNotEmpty() })
        }
    }
}
