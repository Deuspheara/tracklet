/** The menu of a row on a wide window: the desktop's, where the person pressed. */
package app.tavren.tracklet.feature.issues.parts

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ContextMenu
import app.tavren.tracklet.designsystem.MenuPart
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PopoverList
import app.tavren.tracklet.designsystem.PropertyChoices
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rememberCopy
import app.tavren.tracklet.feature.issues.list.IssueListState
import app.tavren.tracklet.feature.issues.list.listCopyEntries
import app.tavren.tracklet.feature.issues.list.rowMenu
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.commands.KeyBinding
import app.tavren.tracklet.presentation.commands.KeyStyle
import app.tavren.tracklet.presentation.menu.IssueAction
import app.tavren.tracklet.presentation.menu.MenuItem

/** What a row's menu asks of its list. */
internal class RowMenuActions(
    val close: () -> Unit,
    val open: (id: String) -> Unit,
    val edit: (IssueEdit) -> Unit,
    val perform: (IssueAction, String) -> Unit,
    val clipboard: (IssueAction, String) -> String?
)

/** The entries that lead to the choices of a property, in a card at their side. */
private val PROPERTY_PAGES = mapOf(
    IssueAction.Status to IssueProperty.Status,
    IssueAction.Assign to IssueProperty.Assignee,
    IssueAction.Priority to IssueProperty.Priority,
    IssueAction.Labels to IssueProperty.Labels,
    IssueAction.Project to IssueProperty.Project,
    IssueAction.Cycle to IssueProperty.Cycle
)

/** The entries whose choices the list opens over the screen rather than beside the menu. */
private val CHOICES_OVER = setOf(IssueAction.DueDate, IssueAction.Estimate)

@Composable
internal fun RowContextMenu(
    title: String,
    id: String,
    issue: Issue,
    state: IssueListState,
    directory: Directory?,
    actions: RowMenuActions
) {
    val copy = rememberCopy()
    val parts = state.rowMenu(id).flatMap { item ->
        when (item) {
            is MenuItem.Header -> listOf(MenuPart.Heading(item.text))

            is MenuItem.Entry -> {
                val property = PROPERTY_PAGES[item.action]
                val line = MenuPart.Line(
                    item.title,
                    onClick = {
                        when {
                            item.action == IssueAction.Open -> {
                                actions.close()
                                actions.open(id)
                            }

                            item.action in CHOICES_OVER -> actions.perform(item.action, id)

                            else -> {
                                actions.close()
                                actions.perform(item.action, id)
                            }
                        }
                    },
                    leading = leadingOf(item.action)?.let { image -> { MenuGlyph(image) } },
                    keys = item.keys.caps(),
                    danger = item.destructive,
                    sub = when {
                        property != null && directory != null -> {
                            { PropertyChoices(property, issue, directory, actions.edit, actions.close) }
                        }

                        item.action == IssueAction.Copy -> {
                            {
                                PopoverList {
                                    val entries = listCopyEntries()
                                    items(entries.size, key = { entries[it].action.name }) { index ->
                                        val entry = entries[index]
                                        PickerRow(entry.title, false, {
                                            actions.clipboard(entry.action, id)?.let(copy)
                                            actions.close()
                                        }, detail = entry.keys.caps().joinToString(" "))
                                    }
                                }
                            }
                        }

                        else -> null
                    }
                )
                if (item.separatorAfter) listOf(line, MenuPart.Separator) else listOf(line)
            }
        }
    }
    ContextMenu(title, parts, actions.close)
}

@Composable
private fun MenuGlyph(image: ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(18.dp))
}

/** The caps of a key, as Android writes them: `Ctrl`, `Shift`, `C`. */
private fun KeyBinding?.caps(): List<String> = this?.chords?.flatMap { it.label(KeyStyle.Words).split("+") }.orEmpty()

private fun leadingOf(action: IssueAction): ImageVector? = when (action) {
    IssueAction.Status -> TrackletIcons.StatusProgress
    IssueAction.Assign, IssueAction.AssignToMe -> TrackletIcons.Person
    IssueAction.Priority -> TrackletIcons.PriorityHigh
    IssueAction.Labels -> TrackletIcons.Label
    IssueAction.DueDate -> TrackletIcons.Calendar
    IssueAction.Estimate -> TrackletIcons.Estimate
    IssueAction.Project -> TrackletIcons.Projects
    IssueAction.Cycle -> TrackletIcons.Cycle
    IssueAction.Duplicate -> TrackletIcons.Compose
    IssueAction.Copy -> TrackletIcons.Link
    IssueAction.Open -> TrackletIcons.Issue
    IssueAction.Archive -> TrackletIcons.Archive
    IssueAction.Delete -> TrackletIcons.Trash
    else -> null
}
