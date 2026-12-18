/** Descriptions and comments, line by line, as the other Tracklet apps write them. */
package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.attachedFile
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.TextBlock
import app.tavren.tracklet.presentation.blocks
import app.tavren.tracklet.presentation.fileSize
import app.tavren.tracklet.presentation.loneFile
import app.tavren.tracklet.presentation.widthOf
import coil3.compose.AsyncImage
import coil3.compose.LocalPlatformContext
import coil3.request.ImageRequest
import kotlinx.coroutines.launch

private val Indent = 20.dp
private val Marker = 20.dp

@Composable
fun RichText(lines: List<Line>, modifier: Modifier = Modifier, style: TextStyle = Tracklet.type.body) {
    val blocks = remember(lines) { blocks(lines) }
    SelectionContainer {
        Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
            blocks.forEach { Block(it, style) }
        }
    }
}

@Composable
private fun Block(block: TextBlock, style: TextStyle) {
    when (block) {
        is TextBlock.Single -> RichLine(block.line, block.number, style)
        is TextBlock.Code -> Preformatted(block.text)
        is TextBlock.Diagram -> DiagramBlock(block.source)
        is TextBlock.Table -> TableBlock(block.rows, style)
        is TextBlock.Toggle -> ToggleBlock(block, style)
    }
}

@Composable
private fun DiagramBlock(source: String) {
    val media = LocalTextMedia.current
    val drawn by produceState<app.tavren.tracklet.model.Diagram?>(null, source) { value = media.diagram(source) }
    // The source stands in while the drawing is asked for, and for what cannot be drawn.
    val diagram = drawn
    if (diagram == null) Preformatted(source) else DiagramDrawing(diagram)
}

@Composable
private fun TableBlock(rows: List<List<List<Span>>>, style: TextStyle) {
    val columns = rows.maxOf { it.size }
    Grid(rows.size, columns) { row, column ->
        val smaller = style.copy(fontSize = style.fontSize * 0.88f)
        Words(
            rows[row].getOrNull(column).orEmpty(),
            if (row == 0) smaller.copy(fontWeight = FontWeight.SemiBold) else smaller
        )
    }
}

@Composable
private fun ToggleBlock(block: TextBlock.Toggle, style: TextStyle) {
    var open by rememberSaveable(block.summary.text) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(start = Indent * block.summary.indent)
                .clickable(
                    onClickLabel = if (open) SharedWords.controlCloseSection else SharedWords.controlOpenSection
                ) {
                    open =
                        !open
                }
                .semantics { stateDescription = if (open) SharedWords.controlOpened else SharedWords.controlClosed },
            horizontalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            Icon(
                TrackletIcons.ChevronDown,
                contentDescription = null,
                tint = Tracklet.colors.textTertiary,
                modifier = Modifier.size(Marker).rotate(if (open) 0f else -90f)
            )
            Words(block.summary.spans, style)
        }
        if (open) {
            block.inside.forEach { RichLine(it, 0, style) }
        }
    }
}

@Composable
private fun RichLine(line: Line, number: Int, style: TextStyle) {
    val colors = Tracklet.colors
    val shift = Modifier.padding(start = Indent * line.indent)
    when (line.kind) {
        LineKind.Heading1 -> Words(line.spans, Tracklet.type.title, shift.semantics { heading() })

        LineKind.Heading2 -> Words(
            line.spans,
            style.copy(fontSize = style.fontSize * 1.15f, fontWeight = FontWeight.SemiBold),
            shift.semantics { heading() }
        )

        LineKind.Heading3 -> Words(
            line.spans,
            style.copy(fontWeight = FontWeight.SemiBold),
            shift.semantics { heading() }
        )

        LineKind.Bullet -> Marked(shift, line.spans, style) {
            Text("•", style = style, color = colors.textTertiary)
        }

        LineKind.Numbered -> Marked(shift, line.spans, style) {
            Text("$number.", style = style, color = colors.textTertiary)
        }

        LineKind.Todo, LineKind.Done -> {
            val done = line.kind == LineKind.Done
            Marked(
                shift,
                line.spans,
                if (done) style.copy(textDecoration = TextDecoration.LineThrough) else style,
                if (done) colors.textTertiary else colors.text
            ) {
                Checkbox(done)
            }
        }

        LineKind.Quote -> Row(shift.height(IntrinsicSize.Min)) {
            Box(Modifier.width(3.dp).fillMaxHeight().background(colors.borderStrong, RoundedCornerShape(2.dp)))
            Words(line.spans, style, Modifier.padding(start = Space.md), colors.textSecondary)
        }

        LineKind.Divider -> HorizontalDivider(color = colors.borderSubtle)

        LineKind.Image -> Picture(line, shift)

        LineKind.Detail -> Words(line.spans, style, shift.padding(start = Marker), colors.textSecondary)

        else -> {
            val file = loneFile(line)
            if (file == null) Words(line.spans, style, shift) else FileCard(file, line.text, shift)
        }
    }
}

/** A file named on a line of its own: its mark, its name and its size. A tap opens it. */
@Composable
private fun FileCard(link: String, words: String, modifier: Modifier) {
    val open = rememberFileOpener()
    val file = LocalTextFiles.current.firstOrNull { it.id == attachedFile(link) }
    val name = file?.filename ?: words.trim()
    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .border(1.dp, Tracklet.colors.borderSubtle, RoundedCornerShape(10.dp))
            .clickable { open(link) }
            .padding(Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        FileMark(name, file?.contentType.orEmpty(), link)
        Text(
            name,
            style = Tracklet.type.secondary,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.MiddleEllipsis,
            modifier = Modifier.weight(1f)
        )
        file?.let { Text(fileSize(it.size), style = Tracklet.type.caption, color = Tracklet.colors.textTertiary) }
    }
}

/** Opens the attached file a link names, through a signed address asked for at the tap. */
@Composable
private fun rememberFileOpener(): (String) -> Unit {
    val media = LocalTextMedia.current
    val browser = LocalUriHandler.current
    val scope = rememberCoroutineScope()
    return { link -> scope.launch { media.address(link)?.let(browser::openUri) } }
}

/** A picture of an attached file or of the web; its words stand in until, or unless, it is had. */
@Composable
private fun Picture(line: Line, modifier: Modifier) {
    val media = LocalTextMedia.current
    val browser = LocalUriHandler.current
    val link = line.spans.firstNotNullOfOrNull { it.link }
    val address by produceState<String?>(null, link) { value = link?.let { media.address(it) } }
    var shown by remember(link) { mutableStateOf(false) }
    Column(modifier) {
        val at = address
        if (at != null) {
            AsyncImage(
                model = ImageRequest.Builder(LocalPlatformContext.current)
                    .data(at)
                    // The address changes each time it is signed; the file it names does not.
                    .memoryCacheKey(link)
                    .build(),
                // A picture without words of its own is still said to be one.
                contentDescription = line.text.ifBlank { SharedWords.controlPicture },
                contentScale = ContentScale.FillWidth,
                onSuccess = { shown = true },
                onError = { shown = false },
                modifier = Modifier
                    .fillMaxWidth(widthOf(link))
                    .clip(RoundedCornerShape(10.dp))
                    .clickable(onClickLabel = SharedWords.controlOpenPicture) { browser.openUri(at) }
            )
        }
        if (!shown) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(
                    TrackletIcons.Paperclip,
                    SharedWords.controlPicture,
                    tint = Tracklet.colors.textTertiary,
                    modifier = Modifier.size(18.dp)
                )
                Words(line.spans.map { it.copy(link = null) }, Tracklet.type.secondary)
            }
        }
    }
}

@Composable
private fun Marked(
    modifier: Modifier,
    spans: List<Span>,
    style: TextStyle,
    color: androidx.compose.ui.graphics.Color = Tracklet.colors.text,
    marker: @Composable () -> Unit
) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
        Box(Modifier.widthIn(min = Marker), contentAlignment = Alignment.TopCenter) { marker() }
        Words(spans, style, color = color)
    }
}

@Composable
private fun Checkbox(done: Boolean) {
    val colors = Tracklet.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .padding(top = 3.dp)
            .size(17.dp)
            .background(if (done) colors.accent else colors.input, shape)
            .border(1.5.dp, if (done) colors.accent else colors.borderStrong, shape)
            .semantics { contentDescription = if (done) SharedWords.controlDone else SharedWords.controlNotDone },
        contentAlignment = Alignment.Center
    ) {
        if (done) Icon(TrackletIcons.Check, null, tint = colors.accentFg, modifier = Modifier.size(13.dp))
    }
}

@Composable
private fun Preformatted(text: String) {
    Box(
        Modifier
            .fillMaxWidth()
            .background(Tracklet.colors.controlActive, RoundedCornerShape(10.dp))
            .horizontalScroll(rememberScrollState())
            .padding(Space.md)
    ) {
        Text(
            text,
            style = Tracklet.type.caption.copy(fontFamily = FontFamily.Monospace),
            color = Tracklet.colors.text,
            softWrap = false
        )
    }
}

@Composable
private fun Words(
    spans: List<Span>,
    style: TextStyle,
    modifier: Modifier = Modifier,
    color: androidx.compose.ui.graphics.Color = Tracklet.colors.text
) {
    Text(styled(spans), modifier = modifier, style = style, color = color)
}

@Composable
private fun styled(spans: List<Span>): AnnotatedString {
    val colors = Tracklet.colors
    val open = rememberFileOpener()
    return buildAnnotatedString {
        spans.forEach { span ->
            val look = SpanStyle(
                fontWeight = if (span.bold) FontWeight.SemiBold else null,
                fontStyle = if (span.italic) FontStyle.Italic else null,
                textDecoration = if (span.strike) TextDecoration.LineThrough else null,
                fontFamily = if (span.code) FontFamily.Monospace else null,
                background = if (span.code) colors.controlActive else androidx.compose.ui.graphics.Color.Unspecified,
                color = if (span.mention != null) colors.accent else androidx.compose.ui.graphics.Color.Unspecified
            )
            val link = span.link
            // Only addresses that leave the app safely are opened.
            if (link != null && (link.startsWith("https://") || link.startsWith("http://"))) {
                withLink(LinkAnnotation.Url(link, TextLinkStyles(SpanStyle(color = colors.accent)))) {
                    withStyle(look) { append(span.text) }
                }
            } else if (link != null && attachedFile(link) != null) {
                val accented = TextLinkStyles(SpanStyle(color = colors.accent))
                withLink(LinkAnnotation.Clickable(link, accented) { open(link) }) {
                    withStyle(look) { append(span.text) }
                }
            } else {
                withStyle(look) { append(span.text) }
            }
        }
    }
}
