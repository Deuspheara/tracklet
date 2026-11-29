package app.tavren.tracklet.designsystem

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import app.tavren.tracklet.model.LineKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class MarkupEditingTest {
    /** A field holding `marked` with the caret where `|` stands. */
    private fun field(marked: String): TextFieldValue =
        TextFieldValue(marked.replace("|", ""), TextRange(marked.indexOf('|')))

    private fun shown(value: TextFieldValue) =
        value.text.substring(0, value.selection.start) + "|" + value.text.substring(value.selection.start)

    @Test
    fun aLineIsGivenAKindAndTakenBack() {
        val point = toggled(field("one\ntw|o"), LineKind.Bullet)

        assertEquals("one\n- tw|o", shown(point))
        assertEquals("one\ntw|o", shown(toggled(point, LineKind.Bullet)))
    }

    @Test
    fun anotherKindReplacesTheOneThereAndKeepsTheIndentation() {
        assertEquals("  [ ] deep|", shown(toggled(field("  - deep|"), LineKind.Todo)))
        assertEquals("## |", shown(toggled(field("|"), LineKind.Heading2)))
    }

    @Test
    fun theNameBeingTypedIsFoundAndWrittenOut() {
        assertEquals("ad", namedAt(field("ask @ad|")))
        assertEquals("", namedAt(field("@|")))
        assertNull(namedAt(field("ada@dem|")))
        assertNull(namedAt(field("ask @ada then|")))
        assertEquals("ask @Ada Lovelace | now", shown(named(field("ask @ad| now"), "@Ada Lovelace")))
    }
}
