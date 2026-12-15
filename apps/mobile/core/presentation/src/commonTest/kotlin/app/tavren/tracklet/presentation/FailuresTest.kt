package app.tavren.tracklet.presentation

import kotlin.test.Test
import kotlin.test.assertEquals

class FailuresTest {
    @Test
    fun aKnownRefusalHasItsOwnSentence() {
        assertEquals(SharedWords.refusedNameLength, refusalWords("name must be 1..=120 chars"))
        assertEquals(SharedWords.refusedKeyUsed, refusalWords("that key is already used"))
        assertEquals(SharedWords.refusedTextLength, refusalWords("the diagram is too long"))
        val denied = "permission denied: only the person who created this, or an admin, can delete it"
        assertEquals(SharedWords.refusedNotYours, refusalWords(denied))
    }

    @Test
    fun anUnknownRefusalIsShownAsWrittenOnlyInEnglish() {
        assertEquals("Something new", refusalWords("something new", english = true))
        assertEquals(SharedWords.refusedOther, refusalWords("something new", english = false))
    }
}
