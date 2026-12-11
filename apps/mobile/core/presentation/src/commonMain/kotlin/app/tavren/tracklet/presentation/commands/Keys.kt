/**
 * Keys as the desktop app's keymap writes them (`crates/desktop/keymap.default.json`): `cmd-k`,
 * `shift-e`, `g i`. The desktop's `cmd` is the platform's main modifier, Command on the iPad and
 * Control on Android, as the desktop's own `ctrl-` twins are on Linux and Windows.
 */
package app.tavren.tracklet.presentation.commands

import app.tavren.tracklet.presentation.SharedWords

/** One key with the modifiers held for it. `key` is lower case: a character, or a name such as `enter`. */
data class Chord(
    val key: String,
    /** The desktop's `cmd` and its `ctrl` twin: Command on the iPad, Control on Android. */
    val primary: Boolean = false,
    val shift: Boolean = false,
    val alt: Boolean = false
) {
    /** As a keycap or a menu shows it. */
    fun label(style: KeyStyle): String {
        val name = KEY_NAMES[key]?.let { if (style == KeyStyle.Apple) it.first else it.second } ?: key.uppercase()
        return when (style) {
            KeyStyle.Apple -> buildString {
                // Apple's order of the modifier symbols.
                if (alt) append('⌥')
                if (shift) append('⇧')
                if (primary) append('⌘')
                append(name)
            }

            KeyStyle.Words -> (
                listOfNotNull("Ctrl".takeIf { primary }, "Alt".takeIf { alt }, "Shift".takeIf { shift }) + name
                ).joinToString("+")
        }
    }

    companion object {
        /** `cmd-shift-c`, `?`, `escape`; null for anything the desktop's notation cannot mean. */
        fun parse(text: String): Chord? {
            val parts = text.split('-')
            val key = parts.last().lowercase()
            if (key.isEmpty() || (key.length > 1 && key !in KEY_NAMES)) return null
            var chord = Chord(key)
            for (modifier in parts.dropLast(1)) {
                chord = when (modifier) {
                    "cmd", "ctrl" -> chord.copy(primary = true)
                    "shift" -> chord.copy(shift = true)
                    "alt" -> chord.copy(alt = true)
                    else -> return null
                }
            }
            return chord
        }
    }
}

/** How keys are written: Apple's symbols (`⇧⌘D`) or words (`Ctrl+Shift+D`), as each platform's menus do. */
enum class KeyStyle { Apple, Words }

/** The chords pressed one after the other for one command: one, or two for `g i`. */
data class KeyBinding(val chords: List<Chord>) {
    fun label(style: KeyStyle): String = chords.joinToString(" ") { it.label(style) }

    /** Whether `pressed` is where this binding begins, without being all of it. */
    fun startsWith(pressed: List<Chord>): Boolean = pressed.size < chords.size && chords.take(pressed.size) == pressed

    companion object {
        /** `g i` or `cmd-k`; fails on what the desktop's notation cannot mean. */
        fun parse(text: String): KeyBinding {
            val chords = text.trim().split(' ').filter { it.isNotEmpty() }.map { part ->
                requireNotNull(Chord.parse(part)) { "not a key: $part in $text" }
            }
            require(chords.isNotEmpty()) { "no key in \"$text\"" }
            return KeyBinding(chords)
        }
    }
}

// The named keys: Apple's symbol, then the word.
private val KEY_NAMES
    get() = mapOf(
        "enter" to ("↩" to "Enter"),
        "escape" to ("⎋" to SharedWords.keyEscape),
        "space" to (SharedWords.keySpace to SharedWords.keySpace),
        "backspace" to ("⌫" to "Backspace"),
        "tab" to ("⇥" to "Tab"),
        "up" to ("↑" to "Up"),
        "down" to ("↓" to "Down"),
        "left" to ("←" to "Left"),
        "right" to ("→" to "Right"),
        "home" to ("↖" to "Home"),
        "end" to ("↘" to "End"),
        "pageup" to ("⇞" to "Page Up"),
        "pagedown" to ("⇟" to "Page Down")
    )
