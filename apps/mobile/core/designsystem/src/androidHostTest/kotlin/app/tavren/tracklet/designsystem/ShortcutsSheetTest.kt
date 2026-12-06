package app.tavren.tracklet.designsystem

import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.Shortcuts
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** TRK-258: the card of keys is read from the registry, and Space is in it. */
class ShortcutsSheetTest : ScreenshotSuite() {
    @Test
    fun everyCommandOfTheRegistryIsListedOnceAGroup() {
        val groups = sheetGroups()
        val listed = groups.flatMap { g -> g.lines.map { it.title } }
        assertTrue(Shortcuts.all.all { it.command.title in listed })
        groups.forEach { g -> assertEquals(g.lines.map { it.title }.distinct(), g.lines.map { it.title }) }
    }

    @Test
    fun aCommandWithTwoKeysShowsBoth() {
        val help = sheetGroups().flatMap { it.lines }.first { it.title == Command.OpenHelp.title }
        assertTrue("?" in help.keys && "or" in help.keys, help.keys)
    }

    @Test
    fun peekIsOnSpace() {
        val peek = sheetGroups().first { it.title == "Lists" }.lines.first { it.title == Command.TogglePeek.title }
        assertEquals("Space", peek.keys)
    }

    @Test
    fun card() = screenshot("shortcuts-sheet-800", width = 800, height = 640) {
        TrackletTheme(dark = false) { ShortcutsSheet {} }
    }
}
