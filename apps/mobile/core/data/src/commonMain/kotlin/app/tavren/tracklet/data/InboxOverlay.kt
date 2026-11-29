/** The inbox as the phone shows it: the server's answer with what waits to be sent laid over it. */
package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.model.PendingChange

internal fun overlaid(kept: Inbox?, pending: List<PendingChange>, now: Long): Inbox? = kept?.let {
    pending.fold(it.awake(now)) { inbox, waiting -> inbox.with(waiting.change, now) }
}

/** Those whose time has come are snoozed no longer. */
private fun Inbox.awake(now: Long): Inbox = items
    .filter { notice -> notice.snoozedUntil?.let { it <= now } == true }
    .fold(this) { inbox, due -> inbox.changing(due.id) { it.copy(snoozedUntil = null) } }

/** The inbox once the change, if it is about notifications, is made. */
private fun Inbox.with(change: Change, now: Long): Inbox = when (change) {
    is Change.ReadNotice -> changing(change.noticeId) { it.copy(read = change.read) }

    is Change.ArchiveNotice -> without(change.noticeId)

    is Change.SnoozeNotice ->
        changing(change.noticeId) { notice -> notice.copy(snoozedUntil = change.until?.takeIf { it > now }) }

    is Change.RestoreNotice -> restoring(change.notice, now)

    is Change.ReadNotices ->
        items
            .filter { !it.read && it.snoozedUntil == null && it.createdAt <= change.through }
            .fold(this) { inbox, seen -> inbox.changing(seen.id) { it.copy(read = true) } }

    else -> this
}

private val Notice.counted: Int get() = if (!read && snoozedUntil == null) 1 else 0

private val Notice.hidden: Int get() = if (snoozedUntil != null) 1 else 0

private fun Inbox.changing(id: String, change: (Notice) -> Notice): Inbox {
    val before = items.firstOrNull { it.id == id } ?: return this
    val after = change(before)
    return copy(
        items = items.map { if (it.id == id) after else it },
        unread = unread + after.counted - before.counted,
        snoozed = snoozed + after.hidden - before.hidden
    )
}

private fun Inbox.without(id: String): Inbox {
    val gone = items.firstOrNull { it.id == id } ?: return this
    return copy(items = items - gone, unread = unread - gone.counted, snoozed = snoozed - gone.hidden)
}

/** `notice` back where its age puts it. */
private fun Inbox.restoring(notice: Notice, now: Long): Inbox {
    if (items.any { it.id == notice.id }) return this
    val back = notice.copy(snoozedUntil = notice.snoozedUntil?.takeIf { it > now })
    val at = items.indexOfFirst { it.createdAt < back.createdAt }.let { if (it < 0) items.size else it }
    return copy(
        items = items.take(at) + back + items.drop(at),
        unread = unread + back.counted,
        snoozed = snoozed + back.hidden
    )
}
