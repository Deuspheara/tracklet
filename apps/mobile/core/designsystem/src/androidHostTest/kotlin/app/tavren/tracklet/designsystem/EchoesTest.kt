package app.tavren.tracklet.designsystem

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class EchoesTest {
    @Test
    fun theFieldsOwnWordsComingBackLateChangeNothing() {
        val echoes = Echoes()
        listOf("C", "Ch", "Che").forEach(echoes::report)

        assertFalse(echoes.isNews("C"))
        // "Ch" was skipped on the way.
        assertFalse(echoes.isNews("Che"))
    }

    @Test
    fun wordsTheScreenSetItselfReplaceThem() {
        val echoes = Echoes()
        echoes.report("Sent")
        assertFalse(echoes.isNews("Sent"))

        assertTrue(echoes.isNews(""))
        // Typing the same words afresh is echoed like any other.
        echoes.report("Sent")
        assertFalse(echoes.isNews("Sent"))
    }
}
