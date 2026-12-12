package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ChoiceDialog
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.model.DiffChange
import app.tavren.tracklet.model.DiffLine
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago

/** What one version of the description changed, line by line, as the server drew it. */
@Composable
internal fun VersionCard(look: VersionLook?, onRetry: () -> Unit, onClose: () -> Unit) {
    val detail = look?.detail
    val clock = LocalWallClock.current
    ChoiceDialog(
        detail?.let {
            SharedWords.versionNumber(it.version.number)
        } ?: SharedWords.versionTitle,
        onClose,
        width = 560.dp
    ) {
        when {
            detail != null -> {
                item(key = "who") {
                    Note(
                        "${detail.version.authorName}, ${ago(detail.version.updatedAt, clock.now())} · " +
                            "+${detail.version.added} −${detail.version.removed}"
                    )
                }
                if (detail.hunks.isEmpty()) item(key = "same") { Note(SharedWords.versionNothing) }
                detail.hunks.forEachIndexed { at, hunk ->
                    item(key = "hunk-$at") { Note(SharedWords.versionLine(hunk.newStart)) }
                    items(hunk.lines.size, key = { "line-$at-$it" }) { Changed(hunk.lines[it]) }
                }
            }

            look?.failed == true -> item(key = "failed") {
                Note(SharedWords.versionFailed)
                WordButton(SharedWords.cyclesRetry, onRetry)
            }

            else -> item(key = "loading") { Note(SharedWords.versionLoading) }
        }
    }
}

@Composable
private fun Note(words: String) = Text(
    words,
    style = Tracklet.type.caption,
    color = Tracklet.colors.textTertiary,
    modifier = Modifier.padding(horizontal = Space.md, vertical = Space.sm)
)

/** A kept, added or removed line, marked by its sign and its colour; read aloud with what happened to it. */
@Composable
private fun Changed(line: DiffLine) {
    val (sign, tone, said) = when (line.change) {
        DiffChange.Added -> Triple("+", Tracklet.colors.ok, SharedWords.versionAdded)
        DiffChange.Removed -> Triple("−", Tracklet.colors.danger, SharedWords.versionRemoved)
        DiffChange.Kept -> Triple(" ", Color.Transparent, SharedWords.versionUnchanged)
    }
    Text(
        "$sign ${line.text}",
        style = Tracklet.type.caption.copy(fontFamily = FontFamily.Monospace),
        color = if (line.change == DiffChange.Kept) Tracklet.colors.textSecondary else Tracklet.colors.text,
        modifier = Modifier
            .fillMaxWidth()
            .background(tone.copy(alpha = if (tone == Color.Transparent) 0f else 0.14f), RoundedCornerShape(4.dp))
            .padding(horizontal = Space.md, vertical = 2.dp)
            .semantics { contentDescription = "$said: ${line.text}" }
    )
}
