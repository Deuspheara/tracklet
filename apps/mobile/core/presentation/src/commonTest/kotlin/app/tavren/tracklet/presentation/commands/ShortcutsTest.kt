package app.tavren.tracklet.presentation.commands

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ShortcutsTest {
    private fun chord(text: String) = requireNotNull(Chord.parse(text))

    @Test
    fun readsTheDesktopsNotation() {
        assertEquals(Chord("c", primary = true, shift = true), Chord.parse("cmd-shift-c"))
        // The desktop's Control twins are the same key here.
        assertEquals(Chord.parse("cmd-k"), Chord.parse("ctrl-k"))
        assertEquals(Chord("/", shift = true), Chord.parse("shift-/"))
        assertEquals(listOf(Chord("g"), Chord("i")), KeyBinding.parse("g i").chords)
        assertNull(Chord.parse("hyper-k"))
        assertNull(Chord.parse("cmd-nothing"))
    }

    @Test
    fun writesKeysAsEachPlatformDoes() {
        assertEquals("⇧⌘D", KeyBinding.parse("cmd-shift-d").label(KeyStyle.Apple))
        assertEquals("Ctrl+Shift+D", KeyBinding.parse("cmd-shift-d").label(KeyStyle.Words))
        assertEquals("⌥⌘L", KeyBinding.parse("cmd-alt-l").label(KeyStyle.Apple))
        assertEquals("G I", KeyBinding.parse("g i").label(KeyStyle.Words))
        assertEquals("⌘⌫", KeyBinding.parse("cmd-backspace").label(KeyStyle.Apple))
    }

    @Test
    fun theEstimateIsShiftEInAListAndEOnTheIssue() {
        assertEquals(KeyBinding.parse("shift-e"), Shortcuts.keysFor(Command.PickEstimate, Scope.Rows))
        assertEquals(KeyBinding.parse("e"), Shortcuts.keysFor(Command.PickEstimate, Scope.Issue))
        assertNull(Shortcuts.keysFor(Command.Archive, Scope.Issue))
    }

    @Test
    fun runsSingleKeysInTheirScopes() {
        val keys = KeySequencer()
        val rows = listOf(Scope.Rows, Scope.List, Scope.App, Scope.Global)
        assertEquals(
            Command.SelectNext,
            (keys.press(chord("j"), rows, typing = false, now = 0) as KeyOutcome.Run).shortcut.command
        )
        assertEquals(KeyOutcome.Unhandled, keys.press(chord("j"), listOf(Scope.Issue, Scope.Global), false, 10))
    }

    @Test
    fun onlyGlobalKeysCountWhileTyping() {
        val keys = KeySequencer()
        val scopes = listOf(Scope.Rows, Scope.List, Scope.Global)
        assertEquals(KeyOutcome.Unhandled, keys.press(chord("c"), scopes, typing = true, now = 0))
        val palette = keys.press(chord("cmd-k"), scopes, typing = true, now = 1)
        assertEquals(Command.OpenPalette, (palette as KeyOutcome.Run).shortcut.command)
    }

    @Test
    fun aSequenceWaitsForItsSecondKey() {
        val keys = KeySequencer()
        val scopes = listOf(Scope.List)
        assertEquals(KeyOutcome.Pending, keys.press(chord("g"), scopes, false, 0))
        val inbox = keys.press(chord("i"), scopes, false, 500)
        assertEquals(Command.GoInbox, (inbox as KeyOutcome.Run).shortcut.command)
    }

    @Test
    fun aSequenceForgetsItsFirstKeyAfterASecond() {
        val keys = KeySequencer()
        val scopes = listOf(Scope.List)
        keys.press(chord("g"), scopes, false, 0)
        // Too late for `g i`: `i` alone is nothing here.
        assertEquals(KeyOutcome.Unhandled, keys.press(chord("i"), scopes, false, 1_500))
    }

    @Test
    fun aKeyThatContinuesNothingStartsAgainOnItsOwn() {
        val keys = KeySequencer()
        val scopes = listOf(Scope.List)
        keys.press(chord("g"), scopes, false, 0)
        val create = keys.press(chord("c"), scopes, false, 100)
        assertEquals(Command.CreateIssue, (create as KeyOutcome.Run).shortcut.command)
    }

    @Test
    fun theFirstScopeWins() {
        val keys = KeySequencer()
        // Escape closes the issue on its page, and clears a selection in a list.
        val onIssue = keys.press(chord("escape"), listOf(Scope.Issue, Scope.Rows), false, 0)
        assertEquals(Command.CloseIssue, (onIssue as KeyOutcome.Run).shortcut.command)
    }
}
