/**
 * Compact cards under a text for its links to Figma, Loom, YouTube, Vimeo or Miro, as the web app
 * draws them (`apps/web/src/features/link-previews/link-preview-card.tsx`). What a link previews as
 * and its thumbnail come from the server: the app never asks the link itself. A link without a
 * preview, or one that could not be asked about, stays a plain link and takes no room here.
 */
package app.tavren.tracklet.designsystem

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.PreviewKind
import app.tavren.tracklet.model.previewLinks
import app.tavren.tracklet.presentation.SharedWords

private val CardHeight = 56.dp
private val CardShape = RoundedCornerShape(8.dp)

/** The cards of a text's links, under it; nothing at all when none has a preview. */
@Composable
fun LinkPreviews(lines: List<Line>, modifier: Modifier = Modifier) {
    val media = LocalTextMedia.current
    val links = remember(lines) { previewLinks(lines) }
    if (links.isEmpty()) return
    val previews by produceState(emptyList<Pair<String, LinkPreview>>(), links, media) {
        value = links.mapNotNull { link -> media.preview(link)?.let { link to it } }
    }
    if (previews.isEmpty()) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        previews.forEach { (link, preview) -> LinkPreviewCard(link, preview) }
    }
}

/** One link's card: its thumbnail or its kind's icon, its title, and who it is from. */
@Composable
fun LinkPreviewCard(link: String, preview: LinkPreview) {
    val colors = Tracklet.colors
    val browser = LocalUriHandler.current
    val icon = preview.kind.icon()
    Row(
        Modifier
            .widthIn(max = 480.dp)
            .fillMaxWidth()
            .height(CardHeight)
            .clip(CardShape)
            .border(1.dp, colors.borderSubtle, CardShape)
            .background(colors.raised)
            .clickable(role = Role.Button, onClickLabel = SharedWords.controlOpenLink) { browser.openUri(link) }
            .padding(end = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        val thumbnail = if (preview.hasThumbnail) thumbnailOf(preview.id) else null
        if (thumbnail != null) {
            Image(
                thumbnail,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.width(96.dp).fillMaxHeight().endRule(colors.borderSubtle)
            )
        } else {
            Box(
                Modifier.width(CardHeight).fillMaxHeight().endRule(colors.borderSubtle),
                contentAlignment = Alignment.Center
            ) {
                Icon(icon, null, tint = colors.textTertiary, modifier = Modifier.size(16.dp))
            }
        }
        Column(Modifier.weight(1f)) {
            Text(
                preview.title ?: link,
                style = Tracklet.type.secondary.copy(fontWeight = FontWeight.Medium),
                color = colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.xs),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(icon, null, tint = colors.textTertiary, modifier = Modifier.size(11.dp))
                Text(
                    listOfNotNull(preview.providerName, preview.author).joinToString(" · "),
                    style = Tracklet.type.caption,
                    color = colors.textTertiary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

/** A preview's thumbnail through the server, or null until, or unless, it is had. */
@Composable
private fun thumbnailOf(id: String): ImageBitmap? {
    val media = LocalTextMedia.current
    val image by produceState<ImageBitmap?>(null, id, media) {
        value = media.thumbnail(id)?.let(::smallBitmap)
    }
    return image
}

/** The widest a thumbnail is kept, in pixels: a card shows it 96 points wide. */
private const val THUMBNAIL_PIXELS = 400

/**
 * A thumbnail decoded no larger than a card needs, which takes a few milliseconds: a provider's
 * may be a whole video frame.
 */
private fun smallBitmap(bytes: ByteArray): ImageBitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    var sample = 1
    while (bounds.outWidth / (sample * 2) >= THUMBNAIL_PIXELS) sample *= 2
    val options = BitmapFactory.Options().apply { inSampleSize = sample }
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)?.asImageBitmap()
}

/** A thin rule along the end edge, between a card's picture and its words. */
private fun Modifier.endRule(color: Color): Modifier = drawWithContent {
    drawContent()
    val width = 1.dp.toPx()
    val x = if (layoutDirection == LayoutDirection.Ltr) size.width - width / 2 else width / 2
    drawLine(color, Offset(x, 0f), Offset(x, size.height), width)
}

private fun PreviewKind.icon(): ImageVector = when (this) {
    PreviewKind.Design -> TrackletIcons.Design
    PreviewKind.Video -> TrackletIcons.Video
    PreviewKind.Board -> TrackletIcons.Board
}
