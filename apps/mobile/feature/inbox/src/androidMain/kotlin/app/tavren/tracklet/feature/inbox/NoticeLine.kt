package app.tavren.tracklet.feature.inbox

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxDefaults
import androidx.compose.material3.SwipeToDismissBoxState
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.DenseInset
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.RowMarks
import app.tavren.tracklet.designsystem.RowPointer
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.listTitleLines
import app.tavren.tracklet.designsystem.markedIndication
import app.tavren.tracklet.designsystem.rowMarks
import app.tavren.tracklet.designsystem.rowPointer
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatMoment

/** The mark of an unread one. */
private val Dot = 8.dp

/** A dense row's corners on a tablet. */
private val DenseShape = RoundedCornerShape(8.dp)

/**
 * Who, what and when, with a dot while it is unread. A swipe from the end deletes it; a long
 * press opens the other actions.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun NoticeLine(
    row: NoticeRow,
    onClick: () -> Unit,
    onActions: () -> Unit,
    onArchive: () -> Unit,
    marks: RowMarks = RowMarks(),
    pointer: RowPointer? = null
) {
    // Not saved with the list: a row brought back must not come back swiped away.
    val threshold = SwipeToDismissBoxDefaults.positionalThreshold
    val swipe = remember { SwipeToDismissBoxState(SwipeToDismissBoxValue.Settled, threshold) }
    LaunchedEffect(swipe.currentValue) {
        if (swipe.currentValue == SwipeToDismissBoxValue.EndToStart) onArchive()
    }
    SwipeToDismissBox(
        state = swipe,
        enableDismissFromStartToEnd = false,
        backgroundContent = {
            Box(
                Modifier.fillMaxSize().background(Tracklet.colors.danger).padding(horizontal = Space.screen),
                contentAlignment = Alignment.CenterEnd
            ) {
                Icon(TrackletIcons.Trash, contentDescription = null, tint = Tracklet.colors.accentFg)
            }
        }
    ) {
        Line(row, onClick, onActions, onArchive, marks, pointer)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Line(
    row: NoticeRow,
    onClick: () -> Unit,
    onActions: () -> Unit,
    onArchive: () -> Unit,
    marks: RowMarks,
    pointer: RowPointer?
) {
    val colors = Tracklet.colors
    val read = row.notice.read
    val interactions = remember { MutableInteractionSource() }
    val unread = stringResource(R.string.phone_inbox_unread)
    val delete = stringResource(R.string.phone_inbox_swipeDelete)
    // On a tablet or a laptop the row is inset and rounded, as the large-screen design draws it.
    val dense = LocalLook.current != Look.Phone
    val shape = if (dense) DenseShape else RectangleShape
    val outer = Modifier.fillMaxWidth().background(colors.canvas)
    Row(
        (if (dense) outer.padding(horizontal = DenseInset, vertical = 2.dp).clip(shape) else outer)
            .rowMarks(marks, interactions, shape)
            .rowPointer(pointer)
            .combinedClickable(
                interactionSource = interactions,
                indication = markedIndication(),
                onLongClick = onActions,
                onLongClickLabel = stringResource(R.string.phone_inbox_actions),
                onClick = onClick
            )
            .semantics {
                if (!read) contentDescription = unread
                // A swipe cannot be made with a screen reader.
                customActions = listOf(
                    CustomAccessibilityAction(delete) {
                        onArchive()
                        true
                    }
                )
            }
            .heightIn(min = if (dense) 0.dp else 68.dp)
            .padding(
                horizontal = if (dense) Space.md else Space.screen,
                vertical = if (dense) 10.dp else Space.sm
            ),
        horizontalArrangement = Arrangement.spacedBy(if (dense) 10.dp else Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // A laptop's row, as the desktop's: a small face, and when and unread at its end.
        val desktop = LocalLook.current == Look.Desktop
        Sender(
            row,
            when {
                desktop -> 24.dp
                dense -> 32.dp
                else -> 40.dp
            },
            // Too small a face to badge: the second line says why.
            badged = !desktop
        )
        Column(Modifier.weight(1f)) {
            val heading = if (dense) Tracklet.type.secondary else Tracklet.type.body
            Row {
                if (!read && !desktop) {
                    // Beside the title's first line, however tall the text is.
                    val line = with(LocalDensity.current) { heading.lineHeight.toDp() }
                    Box(
                        Modifier
                            .padding(top = (line - Dot) / 2, end = Space.sm)
                            .size(Dot)
                            .background(colors.accent, CircleShape)
                    )
                }
                Text(
                    row.heading,
                    style = heading.copy(fontWeight = if (read) FontWeight.Normal else FontWeight.Medium),
                    color = if (read) colors.textTertiary else colors.text,
                    maxLines = if (dense) 1 else listTitleLines(),
                    overflow = TextOverflow.Ellipsis
                )
            }
            Text(
                if (desktop) row.reason else "${row.reason} · ${whenSaid(row)}",
                style = if (dense) Tracklet.type.caption else Tracklet.type.secondary,
                color = colors.textTertiary,
                // A line more than the title, so that when it happened is not cut off.
                maxLines = if (dense) 1 else listTitleLines() + 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        if (desktop) {
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                Box(Modifier.size(Dot).background(if (read) Color.Transparent else colors.accent, CircleShape))
                Text(whenSaid(row), style = Tracklet.type.caption, color = colors.textTertiary)
            }
        }
    }
}

/** How long ago it happened, or until when it is hidden. */
@Composable
private fun whenSaid(row: NoticeRow): String {
    val clock = LocalWallClock.current
    val until = row.notice.snoozedUntil ?: return ago(row.notice.createdAt, clock.now())
    return stringResource(R.string.phone_inbox_snoozedUntil, formatMoment(until, clock.zone(), clock.today()))
}

/** The person it came from, badged with the reason; a reminder has no sender. */
@Composable
private fun Sender(row: NoticeRow, size: Dp, badged: Boolean = true) {
    val colors = Tracklet.colors
    val kind = row.notice.kind
    Box(Modifier.size(size)) {
        val actor = row.actor
        if (actor == null || kind == NoticeKind.Reminder) {
            Box(
                Modifier.size(size).background(colors.controlActive, CircleShape),
                contentAlignment = Alignment.Center
            ) { Icon(glyph(kind), null, tint = colors.textSecondary, modifier = Modifier.size(size / 2)) }
        } else {
            Avatar(actor, size = size)
            if (badged) {
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = 3.dp, y = 3.dp)
                        .size(18.dp)
                        .background(colors.popover, CircleShape),
                    contentAlignment = Alignment.Center
                ) { Icon(glyph(kind), null, tint = colors.textSecondary, modifier = Modifier.size(12.dp)) }
            }
        }
    }
}

internal fun glyph(kind: NoticeKind): ImageVector = when (kind) {
    NoticeKind.Assigned -> TrackletIcons.Person
    NoticeKind.Mentioned -> TrackletIcons.Mention
    NoticeKind.Status -> TrackletIcons.StatusProgress
    NoticeKind.Comment -> TrackletIcons.Quote
    NoticeKind.Reminder -> TrackletIcons.Bell
    NoticeKind.Reaction -> TrackletIcons.Smile
    NoticeKind.Document -> TrackletIcons.Paperclip
    NoticeKind.Other -> TrackletIcons.More
}
