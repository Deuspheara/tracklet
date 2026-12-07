package app.tavren.tracklet.shared

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.runBlocking

class SidebarMemoryTest {
    @Test
    fun theWidthStaysBetweenTheLeastAndTheMost() {
        assertEquals(SIDEBAR_LEAST, clampSidebar(50f))
        assertEquals(SIDEBAR_MOST, clampSidebar(900f))
        assertEquals(260f, clampSidebar(260f))
    }

    @Test
    fun whatWasNotedIsRecalled() = runBlocking {
        val memory = ForgetfulSidebarMemory()
        assertNull(memory.recall("open:team:a"))
        memory.note("open:team:a", "1")
        assertEquals("1", memory.recall("open:team:a"))
    }
}
