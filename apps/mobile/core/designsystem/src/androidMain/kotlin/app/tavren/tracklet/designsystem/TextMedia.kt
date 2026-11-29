package app.tavren.tracklet.designsystem

import androidx.compose.runtime.staticCompositionLocalOf
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.presentation.TextMedia

private object NoMedia : TextMedia {
    override suspend fun address(link: String): String? = null

    override suspend fun diagram(source: String): Diagram? = null
}

val LocalTextMedia = staticCompositionLocalOf<TextMedia> { NoMedia }
