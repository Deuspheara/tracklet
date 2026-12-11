package app.tavren.tracklet.presentation

import kotlin.test.Test
import kotlin.test.assertEquals

class SpokenTest {
    @Test
    fun theFirstLanguageWeHaveIsSpokenAndElseEnglish() {
        val french = LANGUAGES.indexOf("fr")
        assertEquals(french, speaking(listOf("fr")))
        assertEquals(french, speaking(listOf("de", "fr", "en")))
        assertEquals(0, speaking(listOf("de")))
        assertEquals(0, speaking(emptyList()))
    }
}
