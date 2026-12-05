package app.tavren.tracklet.presentation.layout

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class PaneLayoutTest {
    @Test
    fun widthClassesAreGooglesBreakpoints() {
        assertEquals(WidthClass.Compact, WidthClass.of(599f))
        assertEquals(WidthClass.Medium, WidthClass.of(600f))
        assertEquals(WidthClass.Expanded, WidthClass.of(840f))
        assertEquals(WidthClass.Large, WidthClass.of(1200f))
        assertEquals(WidthClass.ExtraLarge, WidthClass.of(1600f))
    }

    @Test
    fun narrowWindowsAreTheSameOnATabletAndALaptop() {
        for (form in FormFactor.entries) {
            assertEquals(LayoutMode.Phone, paneLayout(400f, form).mode)
            assertEquals(Navigation.Bar, paneLayout(400f, form).navigation)
            assertEquals(LayoutMode.Single, paneLayout(700f, form).mode)
            assertEquals(Navigation.Rail, paneLayout(700f, form).navigation)
            assertFalse(paneLayout(700f, form).inboxSplit)
        }
    }

    @Test
    fun aWideTabletShowsTheListAndTheIssueSideBySide() {
        val tablet = paneLayout(1000f, FormFactor.Touch)
        assertEquals(LayoutMode.Split, tablet.mode)
        assertTrue(tablet.issueBesideList)
        assertTrue(tablet.inboxSplit)
        assertEquals(Navigation.Rail, tablet.navigation)
        assertEquals(Navigation.Sidebar, paneLayout(1280f, FormFactor.Touch).navigation)
    }

    @Test
    fun aWideLaptopWorksAsTheDesktopApp() {
        val laptop = paneLayout(1440f, FormFactor.Laptop)
        assertEquals(LayoutMode.Desktop, laptop.mode)
        assertFalse(laptop.issueBesideList)
        assertTrue(laptop.inboxSplit)
        assertEquals(Navigation.Sidebar, laptop.navigation)
        assertFalse(laptop.propertiesRail)
        assertTrue(paneLayout(1600f, FormFactor.Laptop).propertiesRail)
        assertEquals(400f, laptop.listWidth)
    }
}
