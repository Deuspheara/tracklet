package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Attachment
import app.tavren.tracklet.model.FileKind
import app.tavren.tracklet.model.attachedFile
import app.tavren.tracklet.model.fileKind
import app.tavren.tracklet.model.hasThumbnail
import coil3.compose.AsyncImage
import coil3.compose.LocalPlatformContext
import coil3.request.CachePolicy
import coil3.request.ImageRequest

/** The files of the issue shown, so that a text can say the size and kind of those it names. */
val LocalTextFiles = compositionLocalOf<List<Attachment>> { emptyList() }

/** The side of a file's thumbnail or icon: rows with and without a picture line up. */
val FileMarkSide = 36.dp

/**
 * A file's small picture when it is one, else the icon of its kind. The picture comes from `bytes`
 * for a file not sent yet, else from the attached file `link` names.
 */
@Composable
fun FileMark(filename: String, contentType: String, link: String? = null, bytes: ByteArray? = null) {
    val media = LocalTextMedia.current
    val pictured = hasThumbnail(contentType)
    val address by produceState<String?>(null, link, pictured) {
        value = if (pictured && link != null) media.address(link) else null
    }
    val source: Any? = if (pictured) bytes ?: address else null
    var shown by remember(link, bytes) { mutableStateOf(false) }
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier.size(FileMarkSide).clip(shape).background(Tracklet.colors.controlActive),
        contentAlignment = Alignment.Center
    ) {
        if (!shown) {
            Icon(
                fileIcon(fileKind(filename, contentType)),
                contentDescription = null,
                tint = Tracklet.colors.textSecondary,
                modifier = Modifier.size(18.dp)
            )
        }
        if (source != null) {
            AsyncImage(
                model = ImageRequest.Builder(LocalPlatformContext.current)
                    .data(source)
                    // Attached files are private: none is left on the phone's storage.
                    .diskCachePolicy(CachePolicy.DISABLED)
                    .memoryCacheKey(link?.let { "mark:${attachedFile(it)}" })
                    .build(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                onSuccess = { shown = true },
                onError = { shown = false },
                modifier = Modifier.fillMaxSize()
            )
        }
    }
}

private fun fileIcon(kind: FileKind) = when (kind) {
    FileKind.Image -> TrackletIcons.FileImage
    FileKind.Video -> TrackletIcons.FileVideo
    FileKind.Audio -> TrackletIcons.FileAudio
    FileKind.Pdf -> TrackletIcons.FilePdf
    FileKind.Sheet -> TrackletIcons.FileSheet
    FileKind.Code -> TrackletIcons.FileCode
    FileKind.Archive -> TrackletIcons.FileArchive
    FileKind.Text -> TrackletIcons.FileWords
    FileKind.Unknown -> TrackletIcons.FileBlank
}
