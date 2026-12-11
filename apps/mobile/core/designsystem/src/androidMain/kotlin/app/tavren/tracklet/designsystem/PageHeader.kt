package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/**
 * The head of a page of a team, a project or a view: the way back, if there is one, and the
 * page's actions, then what it is called beside its glyph.
 */
@Composable
fun PageHeader(
    title: String,
    onBack: (() -> Unit)?,
    glyph: ImageVector,
    tint: Color = Tracklet.colors.textSecondary,
    /** Drawn in place of the glyph, at the size it is given: a project's own icon. */
    mark: (@Composable (Dp) -> Unit)? = null,
    actions: @Composable () -> Unit
) {
    if (LocalLook.current == Look.Desktop) return DesktopHeader(title, onBack, glyph, tint, mark, actions)
    Column(Modifier.fillMaxWidth()) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.sm),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (onBack != null) {
                CircleButton(TrackletIcons.Back, SharedWords.navBack, onBack)
            } else {
                Spacer(Modifier.size(Space.touch))
            }
            actions()
        }
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm),
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (mark != null) {
                mark(22.dp)
            } else {
                Icon(glyph, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
            }
            Text(
                title,
                style = Tracklet.type.title,
                color = Tracklet.colors.text,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() }
            )
        }
    }
}
