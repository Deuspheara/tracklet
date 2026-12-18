package app.tavren.tracklet.presentation

import kotlin.test.Test
import kotlin.test.assertEquals

class ShortNameTest {
    @Test
    fun aPersonIsShortenedToTheirFirstNameButADeletedAccountIsSaidWhole() {
        assertEquals("Ada", shortName("Ada Lovelace"))
        assertEquals(SharedWords.deleteDeletedUser, shortName(SharedWords.deleteDeletedUser))
    }
}
