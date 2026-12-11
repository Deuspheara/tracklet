/** The cards over the inbox: what to do to one notification, and which kinds to see. */
package app.tavren.tracklet.feature.inbox

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.presentation.formatMoment
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.snoozeChoices

@Composable
private fun Glyph(image: ImageVector) {
    Icon(image, contentDescription = null, tint = Tracklet.colors.textTertiary, modifier = Modifier.size(20.dp))
}

/** What can be done with one notification. */
@Composable
internal fun ActionsCard(row: NoticeRow, actions: InboxActions) {
    val clock = LocalWallClock.current
    PickerCard(row.notice.issue?.identifier ?: stringResource(R.string.phone_inbox_notification), {
        actions.actOn(null)
    }) {
        item(key = "read") {
            PickerRow(
                stringResource(if (row.notice.read) R.string.phone_inbox_markUnread else R.string.phone_inbox_markRead),
                false,
                { actions.setRead(row, !row.notice.read) },
                { Glyph(TrackletIcons.Inbox) }
            )
        }
        if (row.notice.snoozedUntil != null) {
            item(key = "unsnooze") {
                PickerRow(stringResource(R.string.phone_inbox_unsnooze), false, {
                    actions.unsnooze(row)
                }, { Glyph(TrackletIcons.Bell) })
            }
        }
        item(key = "snooze") {
            Text(
                stringResource(
                    if (row.notice.snoozedUntil ==
                        null
                    ) {
                        R.string.phone_inbox_snooze
                    } else {
                        R.string.phone_inbox_snoozeAgain
                    }
                ),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier
                    .padding(start = Space.md, top = Space.md, bottom = Space.xs)
                    .semantics { heading() }
            )
        }
        items(snoozeChoices(clock.now(), clock.zone()), key = { it.first }) { (name, until) ->
            PickerRow(
                name,
                false,
                { actions.snooze(row, until) },
                { Glyph(TrackletIcons.Clock) },
                detail = formatMoment(until, clock.zone(), clock.today())
            )
        }
        item(key = "delete") {
            PickerRow(stringResource(R.string.phone_inbox_delete), false, {
                actions.archive(row)
            }, { Glyph(TrackletIcons.Trash) })
        }
    }
}

/** Which kinds of notification to see: any number of them, none meaning all. */
@Composable
internal fun KindsCard(view: InboxView, onChange: (InboxView) -> Unit, onClose: () -> Unit) {
    PickerCard(stringResource(R.string.phone_inbox_filter), onClose) {
        if (view.kinds.isNotEmpty()) {
            item(key = "clear") {
                PickerRow(stringResource(R.string.phone_inbox_clearFilters), false, {
                    onChange(view.copy(kinds = emptySet()))
                })
            }
        }
        items(NoticeKind.entries, key = { it.name }) { kind ->
            val chosen = kind in view.kinds
            PickerRow(
                kind.label(),
                chosen,
                { onChange(view.copy(kinds = if (chosen) view.kinds - kind else view.kinds + kind)) },
                { Glyph(glyph(kind)) }
            )
        }
    }
}
