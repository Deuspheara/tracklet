/** The choice of a project's icon and colour. */
package app.tavren.tracklet.feature.issues.project

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.presentation.lookName

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MarkPicker(state: ProjectState, actions: ProjectActions) {
    PickerCard(stringResource(R.string.phone_project_mark), { actions.choosing(false) }) {
        item(key = "mark") {
            Box(Modifier.fillMaxWidth().padding(Space.md), contentAlignment = Alignment.Center) {
                ProjectMark(state.icon, state.color, size = 56.dp, name = state.name)
            }
        }
        item(key = "icons") {
            Grid {
                Companions.icons.forEach { icon ->
                    Choice(lookName(icon), icon == state.icon, RoundedCornerShape(12.dp), {
                        actions.icon(icon)
                    }) {
                        ProjectMark(icon, state.color, size = 36.dp)
                    }
                }
            }
        }
        item(key = "colours") {
            Grid {
                Companions.swatches.forEach { swatch ->
                    val chosen = swatch.equals(state.color, ignoreCase = true)
                    Choice(lookName(swatch), chosen, CircleShape, { actions.color(swatch) }) {
                        Box(Modifier.size(28.dp).clip(CircleShape).background(colorOf(swatch)))
                    }
                }
            }
        }
        item(key = "default") {
            Box(Modifier.fillMaxWidth().padding(Space.md), contentAlignment = Alignment.Center) {
                WordButton(stringResource(R.string.phone_project_defaultIcon), { actions.icon(null) })
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Grid(tiles: @Composable () -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) { tiles() }
}

@Composable
private fun Choice(
    name: String,
    chosen: Boolean,
    shape: androidx.compose.ui.graphics.Shape,
    onClick: () -> Unit,
    content: @Composable () -> Unit
) {
    val ring = if (chosen) Tracklet.colors.borderFocus else Tracklet.colors.borderSubtle
    Box(
        Modifier
            .size(48.dp)
            .clip(shape)
            .border(BorderStroke(if (chosen) 2.dp else 1.dp, ring), shape)
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = name
                role = Role.RadioButton
                selected = chosen
            },
        contentAlignment = Alignment.Center
    ) { content() }
}
