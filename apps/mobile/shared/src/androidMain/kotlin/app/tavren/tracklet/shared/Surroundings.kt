package app.tavren.tracklet.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import app.tavren.tracklet.data.Media
import app.tavren.tracklet.designsystem.LocalTextMedia
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.presentation.TextMedia
import coil3.ImageLoader
import coil3.compose.setSingletonImageLoaderFactory
import org.koin.compose.koinInject

/** What every screen of the app needs around it: where the pictures and drawings of texts come from. */
@Composable
internal fun Surroundings(content: @Composable () -> Unit) {
    // Pictures stay in memory only: attached files are private, and are not left on the phone.
    setSingletonImageLoaderFactory { context -> ImageLoader.Builder(context).diskCache(null).build() }
    val media: Media = koinInject()
    val texts = remember(media) {
        object : TextMedia {
            override suspend fun address(link: String): String? = media.address(link)

            override suspend fun diagram(source: String): Diagram? = media.diagram(source)

            override suspend fun preview(link: String): LinkPreview? = media.preview(link)

            override suspend fun thumbnail(previewId: String): ByteArray? = media.thumbnail(previewId)
        }
    }
    CompositionLocalProvider(LocalTextMedia provides texts, content = content)
}
