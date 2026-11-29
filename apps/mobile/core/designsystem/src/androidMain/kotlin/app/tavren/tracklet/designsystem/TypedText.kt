package app.tavren.tracklet.designsystem

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

/**
 * Tells a field's own words, coming back from the screen that holds them, from words the screen
 * set by itself. A screen answers a moment after each key, so what comes back may be behind what
 * has been typed since.
 */
internal class Echoes {
    private val reported = ArrayDeque<String>()

    fun report(words: String) = reported.addLast(words)

    /** True when `words` are the screen's own, to replace what the field holds. */
    fun isNews(words: String): Boolean {
        val echo = reported.indexOf(words)
        if (echo < 0) {
            reported.clear()
            return true
        }
        // The ones before it were skipped on the way.
        repeat(echo + 1) { reported.removeFirst() }
        return false
    }
}

/** What a text field holds, and what to do when it is edited. */
internal class Typed(val value: TextFieldValue, val edit: (TextFieldValue) -> Unit)

/**
 * The words of a field, kept by the field: drawing the screen's late answer would undo what was
 * typed meanwhile and move the caret. Words the field did not report, as when it is cleared or
 * filled, replace its own. `accept` shapes what is typed before it is kept.
 */
@Composable
internal fun rememberTyped(words: String, onChange: (String) -> Unit, accept: (String) -> String = { it }): Typed {
    var held by remember { mutableStateOf(TextFieldValue(words, TextRange(words.length))) }
    val echoes = remember { Echoes() }
    LaunchedEffect(words) {
        if (echoes.isNews(words) && words != held.text) held = TextFieldValue(words, TextRange(words.length))
    }
    return Typed(held) { edited ->
        val kept = accept(edited.text)
        val next = if (kept == edited.text) edited else TextFieldValue(kept, TextRange(kept.length))
        val changed = next.text != held.text
        held = next
        if (changed) {
            echoes.report(next.text)
            onChange(next.text)
        }
    }
}
