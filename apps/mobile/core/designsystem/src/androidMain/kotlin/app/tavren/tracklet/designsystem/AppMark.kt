package app.tavren.tracklet.designsystem

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import app.tavren.tracklet.designsystem.generated.TrackletLogo

/** The corner of the icon's square, as a share of its side. */
private const val CORNER = 186f / 824f

/** The app's icon, lifted from the ground by a shadow of its own colour when [raised]. */
@Composable
fun AppMark(size: Dp, modifier: Modifier = Modifier, raised: Boolean = false) {
    val tint = Color(0xFF2A2E7A)
    Image(
        TrackletLogo,
        contentDescription = null,
        modifier = modifier
            .size(size)
            .then(
                if (raised) {
                    Modifier.shadow(size / 6, RoundedCornerShape(size * CORNER), ambientColor = tint, spotColor = tint)
                } else {
                    Modifier
                }
            )
    )
}
