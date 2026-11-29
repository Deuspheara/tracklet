/** What the editor does to the words being typed. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.editorMark

/** The words of the editor and where the caret is in them, counted in UTF-16 units. */
data class Typing(val text: String, val caret: Int)

/** The kinds the format bar offers, in its order. */
val formatKinds =
    listOf(LineKind.Heading2, LineKind.Bullet, LineKind.Numbered, LineKind.Todo, LineKind.Quote, LineKind.Code)

/** Any mark a line may begin with, longest first. */
private val marks = LineKind.entries.map(::editorMark).filter { it.isNotEmpty() }.sortedByDescending { it.length }

/**
 * `typing` once the line the caret is on is made a `kind`, or plain words again if it already is
 * one. Its indentation stays.
 */
fun toggled(typing: Typing, kind: LineKind): Typing {
    val text = typing.text
    val caret = typing.caret
    val start = text.lastIndexOf('\n', caret - 1) + 1
    var from = start
    while (text.startsWith("  ", from)) from += 2
    val wanted = editorMark(kind)
    val held = marks.firstOrNull { text.startsWith(it, from) }.orEmpty()
    val put = if (held == wanted) "" else wanted
    val changed = text.substring(0, from) + put + text.substring(from + held.length)
    // The caret stays with the words it was among.
    val moved = if (caret < from) caret else (caret + put.length - held.length).coerceAtLeast(from + put.length)
    return Typing(changed, moved.coerceAtMost(changed.length))
}

/** The name being typed after an `@` just before the caret, or null when none is. */
fun namedAt(typing: Typing): String? {
    val before = typing.text.substring(0, typing.caret)
    val at = before.lastIndexOf('@')
    // An address such as ada@demo.test names nobody.
    if (at < 0 || (at > 0 && !before[at - 1].isWhitespace())) return null
    val typed = before.substring(at + 1)
    return typed.takeIf { word -> word.length <= LONGEST_NAME && word.none { it.isWhitespace() } }
}

private const val LONGEST_NAME = 30

/** `typing` once the name being typed is written out as `written` (`@Name`). */
fun named(typing: Typing, written: String): Typing {
    val typed = namedAt(typing) ?: return typing
    val at = typing.caret - typed.length - 1
    val put = "$written "
    return Typing(typing.text.replaceRange(at, typing.caret, put), at + put.length)
}
