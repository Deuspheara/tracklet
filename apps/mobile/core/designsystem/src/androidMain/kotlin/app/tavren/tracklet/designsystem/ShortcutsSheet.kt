/** The keys of the app in a card of a wide window, read from the registry the keys themselves are bound from. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.KeyStyle
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.commands.Shortcut
import app.tavren.tracklet.presentation.commands.Shortcuts

/** A command and the keys that do it, as the card writes a line. */
data class ShortcutLine(val title: String, val keys: String)

/** A part of the card: a heading and its lines. */
data class ShortcutGroup(val title: String, val lines: List<ShortcutLine>)

private val GROUPS get() = listOf(
    SharedWords.groupGeneral to listOf(Scope.Global, Scope.App),
    SharedWords.groupLists to listOf(Scope.List, Scope.Rows, Scope.ListRows, Scope.AllRows),
    SharedWords.groupBoard to listOf(Scope.Board),
    SharedWords.navInbox to listOf(Scope.Inbox),
    SharedWords.menuIssue to listOf(Scope.Issue)
)

/** The groups of the card, from `shortcuts`: each command once with all its keys, in the order of the registry. */
fun sheetGroups(shortcuts: List<Shortcut> = Shortcuts.all, style: KeyStyle = KeyStyle.Words): List<ShortcutGroup> =
    GROUPS.mapNotNull { (title, scopes) ->
        val lines = shortcuts.filter { it.scope in scopes }
            .groupBy { it.command }
            .map { (command, found) ->
                ShortcutLine(command.title, found.map { it.keys.label(style) }.distinct().joinToString("  or  "))
            }
        if (lines.isEmpty()) null else ShortcutGroup(title, lines)
    }

@Composable
fun ShortcutsSheet(onClose: () -> Unit) {
    ModalCard(SharedWords.commandOpenHelp, onClose, width = 560.dp, height = 560.dp) {
        ShortcutsList(sheetGroups())
    }
}

@Composable
internal fun ShortcutsList(groups: List<ShortcutGroup>) {
    Column(
        Modifier.verticalScroll(rememberScrollState()).padding(horizontal = Space.lg, vertical = Space.sm),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        groups.forEach { group ->
            Text(
                group.title,
                Modifier.padding(top = Space.sm).semantics { heading() },
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text
            )
            group.lines.forEach { line ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.md)) {
                    Text(line.title, Modifier.weight(1f), style = Tracklet.type.secondary, color = Tracklet.colors.text)
                    Text(line.keys, style = Tracklet.type.caption, color = Tracklet.colors.textSecondary)
                }
            }
        }
    }
}
