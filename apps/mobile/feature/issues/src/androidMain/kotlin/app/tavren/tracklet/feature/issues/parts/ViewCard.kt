/** Keeping a list as a view, and changing one: its name and who sees it. */
package app.tavren.tracklet.feature.issues.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.CoversScreen
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PlainField
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.popoverStyle
import app.tavren.tracklet.designsystem.popoverSurface
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.ViewScope
import app.tavren.tracklet.model.scope
import app.tavren.tracklet.presentation.SharedWords

/**
 * A card in the middle of the screen: the view's name and who sees it. `editing` is the view being
 * changed, null for a new one; `team` is the list's team, which a view may be shared with.
 */
@Composable
internal fun ViewCard(
    editing: SavedView?,
    team: String?,
    onSave: (name: String, scope: ViewScope) -> Unit,
    onDelete: () -> Unit,
    onClose: () -> Unit
) {
    val style = popoverStyle(LocalLook.current)
    var name by remember { mutableStateOf(editing?.name.orEmpty()) }
    var scope by remember { mutableStateOf(editing?.scope() ?: ViewScope.Me) }
    val focus = remember { FocusRequester() }
    val title = if (editing == null) SharedWords.viewSave else SharedWords.viewEdit
    CoversScreen(modal = true)
    Box(
        Modifier
            .fillMaxSize()
            .background(Tracklet.colors.overlay)
            .pointerInput(Unit) { detectTapGestures { onClose() } },
        contentAlignment = Alignment.Center
    ) {
        Column(
            Modifier
                .width(420.dp)
                .popoverSurface(style)
                .pointerInput(Unit) { detectTapGestures {} }
                .onPreviewKeyEvent {
                    val escape = it.key == Key.Escape && it.type == KeyEventType.KeyDown
                    if (escape) onClose()
                    escape
                }
                .semantics { paneTitle = title }
                .padding(Space.lg),
            verticalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            Text(
                title,
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text,
                modifier = Modifier.semantics { heading() }
            )
            Box(
                Modifier
                    .fillMaxWidth()
                    .background(Tracklet.colors.controlActive, RoundedCornerShape(style.rowRadius))
                    .heightIn(min = style.rowHeight)
                    .padding(horizontal = Space.md),
                contentAlignment = Alignment.CenterStart
            ) {
                PlainField(
                    name,
                    { name = it },
                    SharedWords.viewName,
                    style = Tracklet.type.body,
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth().focusRequester(focus)
                )
            }
            Text(SharedWords.viewWho, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            val scopes = ViewScope.entries.filter { it != ViewScope.Team || team != null || scope == ViewScope.Team }
            scopes.forEach { option ->
                PickerRow(
                    when (option) {
                        ViewScope.Me -> SharedWords.viewOnlyMe
                        ViewScope.Team -> SharedWords.viewTheTeam
                        ViewScope.Everyone -> SharedWords.viewEveryone
                    },
                    option == scope,
                    { scope = option }
                )
            }
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (editing != null) {
                    WordButton(SharedWords.viewDelete, onDelete, quiet = true)
                    Box(Modifier.weight(1f))
                }
                WordButton(SharedWords.viewCancel, onClose, quiet = true)
                WordButton(SharedWords.viewKeep, { onSave(name, scope) }, enabled = name.isNotBlank())
            }
        }
    }
}
