package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals

class SharedContentTest {
    private fun of(text: String, title: String = "") = SharedContent(title, text).asIssue()

    @Test
    fun aNamedAddressIsTitledByItsName() {
        assertEquals("A page" to "https://a.test/x", of("https://a.test/x", "A page"))
    }

    @Test
    fun anAddressAloneIsNoTitle() {
        assertEquals("" to "https://a.test/x", of("https://a.test/x"))
    }

    @Test
    fun theFirstLineOfWordsIsTheTitle() {
        assertEquals("Fix it" to "It broke.\nTwice.", of("Fix it\nIt broke.\nTwice."))
        assertEquals("Fix it" to "", of(" Fix it "))
    }

    @Test
    fun wordsTooLongForATitleStayTogether() {
        val long = "word ".repeat(60).trim()

        assertEquals("" to long, of(long))
    }

    @Test
    fun theSameWordsAreNotSaidTwice() {
        assertEquals("Hello" to "", of("Hello", "Hello"))
    }
}
