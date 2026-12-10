package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals

class CompanionsTest {
    @Test
    fun defaultsAreCutFromTheLastFourBytesAsOnTheServer() {
        // Two UUIDv7 made together: same first bytes. Their ends are 0 and 13.
        val a = "01a261bf-b463-7644-acd1-85a800000000"
        val b = "01a261bf-b463-7a10-9f02-11c30000000d"
        assertEquals(AvatarLook("cat", "wink"), Companions.look(a))
        assertEquals(AvatarLook("blob", "happy"), Companions.look(b))
        assertEquals(AvatarLook("robot", "happy"), Companions.look(b, agent = true))
        assertEquals("device-mobile", Companions.icon(a))
        assertEquals("bug", Companions.icon(b))
    }
}
