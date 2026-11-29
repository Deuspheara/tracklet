package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** Why someone was told. */
@Serializable
enum class NoticeKind { Assigned, Mentioned, Status, Comment, Reminder, Reaction, Document, Other }

@Serializable
data class Notice(
    val id: String,
    val kind: NoticeKind,
    /** The issue's or document's title. */
    val title: String,
    val actorId: String,
    val createdAt: Long,
    val read: Boolean,
    /** Absent when it is not about an issue. */
    val issue: IssueLink? = null,
    val fromAgent: Boolean = false,
    /** Set while it is hidden until later. */
    val snoozedUntil: Long? = null
)

/**
 * The newest first, the snoozed among them. `unread` counts those that are not snoozed, `snoozed`
 * those that are.
 */
@Serializable
data class Inbox(val items: List<Notice> = emptyList(), val unread: Int = 0, val snoozed: Int = 0)

/** How the person likes to see the inbox. */
@Serializable
data class InboxView(
    val showRead: Boolean = true,
    val showSnoozed: Boolean = false,
    val unreadFirst: Boolean = false,
    /** Only these kinds; none means all. */
    val kinds: Set<NoticeKind> = emptySet()
)
