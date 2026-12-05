/** Keys as they are pressed, turned into commands, sequences such as `g i` included. */
package app.tavren.tracklet.presentation.commands

/** What a key press comes to. */
sealed interface KeyOutcome {
    /** Run it; the key is used. */
    data class Run(val shortcut: Shortcut) : KeyOutcome

    /** The start of a sequence: the key is used, the next one decides. */
    data object Pending : KeyOutcome

    /** No command here: the key goes on to the screen, a text field for one. */
    data object Unhandled : KeyOutcome
}

/**
 * Turns presses into commands for one window. A sequence waits for its next key at most
 * `timeoutMillis`, as on the desktop; a key that continues no sequence starts over on its own.
 */
class KeySequencer(private val shortcuts: List<Shortcut> = Shortcuts.all, private val timeoutMillis: Long = 1_000) {
    private var pending: List<Chord> = emptyList()
    private var pendingSince = 0L

    /**
     * `chord` pressed at `now` (milliseconds) where `scopes` count, the most particular first;
     * `typing` when a text field has the keyboard, so that only [Scope.Global] keys count.
     */
    fun press(chord: Chord, scopes: List<Scope>, typing: Boolean, now: Long): KeyOutcome {
        if (pending.isNotEmpty() && now - pendingSince > timeoutMillis) pending = emptyList()
        val live = scopes.filter { !typing || it.whileTyping }
            .flatMap { scope -> shortcuts.filter { it.scope == scope } }
        val continued = pending.isNotEmpty()
        val outcome = after(pending + chord, live, now)
        // A key that continues nothing is read again as the first of its own.
        return if (outcome == KeyOutcome.Unhandled && continued) after(listOf(chord), live, now) else outcome
    }

    /** Forget a sequence begun, as when the window loses focus. */
    fun reset() {
        pending = emptyList()
    }

    private fun after(pressed: List<Chord>, live: List<Shortcut>, now: Long): KeyOutcome {
        live.firstOrNull { it.keys.chords == pressed }?.let {
            pending = emptyList()
            return KeyOutcome.Run(it)
        }
        if (live.any { it.keys.startsWith(pressed) }) {
            pending = pressed
            pendingSince = now
            return KeyOutcome.Pending
        }
        pending = emptyList()
        return KeyOutcome.Unhandled
    }
}
