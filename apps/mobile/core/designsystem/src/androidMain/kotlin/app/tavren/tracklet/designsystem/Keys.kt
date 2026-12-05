/**
 * A hardware keyboard's keys as the shared commands (`presentation.commands`): Control stands for
 * the desktop's `cmd`, and Meta is left to the system, whose Meta+/ lists the shortcuts given by
 * [shortcutGroups]. Without a hardware keyboard nothing here takes focus or changes a thing.
 */
package app.tavren.tracklet.designsystem

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.res.Configuration
import android.view.KeyEvent as AndroidKey
import android.view.KeyboardShortcutGroup
import android.view.KeyboardShortcutInfo
import androidx.compose.foundation.focusable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import app.tavren.tracklet.presentation.commands.Chord
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.KeyOutcome
import app.tavren.tracklet.presentation.commands.KeySequencer
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.commands.Shortcuts

// Key codes and the desktop keymap's names for them.
private val NAMED = mapOf(
    AndroidKey.KEYCODE_ENTER to "enter",
    AndroidKey.KEYCODE_NUMPAD_ENTER to "enter",
    AndroidKey.KEYCODE_ESCAPE to "escape",
    AndroidKey.KEYCODE_SPACE to "space",
    AndroidKey.KEYCODE_DEL to "backspace",
    AndroidKey.KEYCODE_TAB to "tab",
    AndroidKey.KEYCODE_DPAD_UP to "up",
    AndroidKey.KEYCODE_DPAD_DOWN to "down",
    AndroidKey.KEYCODE_DPAD_LEFT to "left",
    AndroidKey.KEYCODE_DPAD_RIGHT to "right",
    AndroidKey.KEYCODE_MOVE_HOME to "home",
    AndroidKey.KEYCODE_MOVE_END to "end",
    AndroidKey.KEYCODE_PAGE_UP to "pageup",
    AndroidKey.KEYCODE_PAGE_DOWN to "pagedown",
    AndroidKey.KEYCODE_SLASH to "/",
    AndroidKey.KEYCODE_LEFT_BRACKET to "[",
    AndroidKey.KEYCODE_RIGHT_BRACKET to "]",
    AndroidKey.KEYCODE_PERIOD to ".",
    AndroidKey.KEYCODE_COMMA to ",",
    AndroidKey.KEYCODE_MINUS to "-",
    AndroidKey.KEYCODE_EQUALS to "="
)

/** The key of an Android key code as the keymap writes it, or null. */
internal fun keyName(code: Int): String? = when (code) {
    in AndroidKey.KEYCODE_A..AndroidKey.KEYCODE_Z -> ('a' + (code - AndroidKey.KEYCODE_A)).toString()
    in AndroidKey.KEYCODE_0..AndroidKey.KEYCODE_9 -> ('0' + (code - AndroidKey.KEYCODE_0)).toString()
    else -> NAMED[code]
}

/** The Android key code of a keymap key, or null. */
internal fun keyCode(name: String): Int? = when {
    name.length == 1 && name[0] in 'a'..'z' -> AndroidKey.KEYCODE_A + (name[0] - 'a')
    name.length == 1 && name[0] in '0'..'9' -> AndroidKey.KEYCODE_0 + (name[0] - '0')
    else -> NAMED.entries.firstOrNull { it.value == name }?.key
}

/**
 * The chord a key press makes, by the key's position as the keymap names it, so that `?` is
 * `shift-/`. Null for a release, for Meta (the system's), and for keys the keymap has no name for.
 */
fun KeyEvent.chord(): Chord? {
    if (type != KeyEventType.KeyDown || isMetaPressed) return null
    val name = keyName(key.nativeKeyCode) ?: return null
    return Chord(name, primary = isCtrlPressed, shift = isShiftPressed, alt = isAltPressed)
}

/** A sequencer for one screen, that knows only of `commands`: other keys go on untouched. */
@Composable
fun rememberKeySequencer(commands: Set<Command>): KeySequencer =
    remember(commands) { KeySequencer(Shortcuts.all.filter { it.command in commands }) }

/**
 * The keys of a screen. `scopes` say where it is, the most particular first; `onCommand` runs a
 * command and says whether it did. A key that runs nothing goes on to the screen.
 */
fun Modifier.commandKeys(
    sequencer: KeySequencer,
    scopes: List<Scope>,
    modality: InputModality? = null,
    now: () -> Long = System::currentTimeMillis,
    onCommand: (Command) -> Boolean
): Modifier = onPreviewKeyEvent { event ->
    val chord = event.chord() ?: return@onPreviewKeyEvent false
    modality?.keyboard = true
    when (val outcome = sequencer.press(chord, scopes, typing = false, now = now())) {
        is KeyOutcome.Run -> onCommand(outcome.shortcut.command)
        KeyOutcome.Pending -> true
        KeyOutcome.Unhandled -> false
    }
}

/** Whether a hardware keyboard is there now. */
@Composable
fun hasHardwareKeyboard(): Boolean {
    val configuration = LocalConfiguration.current
    return configuration.keyboard != Configuration.KEYBOARD_NOKEYS &&
        configuration.hardKeyboardHidden != Configuration.HARDKEYBOARDHIDDEN_YES
}

/**
 * Where a screen's keys arrive: with a hardware keyboard, the screen takes the keyboard's focus
 * when it is shown, so that its keys work before anything in it is focused. Without one, nothing.
 */
@Composable
fun Modifier.keyboardHome(keyboard: Boolean = hasHardwareKeyboard()): Modifier {
    if (!keyboard) return this
    val home = remember { FocusRequester() }
    LaunchedEffect(home) { runCatching { home.requestFocus() } }
    return focusRequester(home).focusable()
}

/** Opens the system's list of shortcuts (Meta+/), which [shortcutGroups] fills. */
@Composable
fun rememberShortcutsHelper(): () -> Unit {
    val context = LocalContext.current
    return remember(context) { { context.activity()?.requestShowKeyboardShortcuts() } }
}

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/** The commands the phone and tablet screens answer from a keyboard, in the system's list. */
val keyboardCommands: Set<Command> = setOf(
    Command.SelectNext,
    Command.SelectPrevious,
    Command.ToggleSelect,
    Command.ExtendSelectionUp,
    Command.ExtendSelectionDown,
    Command.SelectAll,
    Command.ClearSelection,
    Command.OpenIssue,
    Command.CreateIssue,
    Command.PickStatus,
    Command.PickAssignee,
    Command.PickPriority,
    Command.PickLabel,
    Command.PickDue,
    Command.PickEstimate,
    Command.OpenIssueMenu,
    Command.InboxToggleUnread,
    Command.InboxSnooze,
    Command.OpenHelp
)

/**
 * The groups of the system's shortcut list, from the shared registry: one key each, sequences
 * (`g i`) left out, as the list cannot show them.
 */
fun shortcutGroups(): List<KeyboardShortcutGroup> {
    fun group(title: String, scopes: List<Scope>): KeyboardShortcutGroup {
        val seen = mutableSetOf<Command>()
        val items = Shortcuts.inScopes(scopes).mapNotNull { shortcut ->
            val chord = shortcut.keys.chords.singleOrNull() ?: return@mapNotNull null
            if (shortcut.command !in keyboardCommands || !seen.add(shortcut.command)) return@mapNotNull null
            val code = keyCode(chord.key) ?: return@mapNotNull null
            var modifiers = 0
            if (chord.primary) modifiers = modifiers or AndroidKey.META_CTRL_ON
            if (chord.shift) modifiers = modifiers or AndroidKey.META_SHIFT_ON
            if (chord.alt) modifiers = modifiers or AndroidKey.META_ALT_ON
            KeyboardShortcutInfo(shortcut.command.title, code, modifiers)
        }
        return KeyboardShortcutGroup(title, items)
    }
    return listOf(
        group("Lists", listOf(Scope.List, Scope.Rows, Scope.ListRows, Scope.AllRows, Scope.App)),
        group("Inbox", listOf(Scope.Inbox))
    ).filter { it.items.isNotEmpty() }
}
