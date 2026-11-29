/** The inbox as `/api/web` writes it. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Inbox
import app.tavren.tracklet.model.Notice
import app.tavren.tracklet.model.NoticeKind
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
internal data class InboxAnswer(val items: List<NoticeDto>, val unread: Int, val snoozed: Int) {
    fun toModel() = Inbox(items.map { it.toModel() }, unread, snoozed)
}

@Serializable
internal data class NoticeDto(
    val id: String,
    val kind: Int,
    val title: String,
    @SerialName("actor_id") val actorId: String,
    @SerialName("created_at") val createdAt: Long,
    val read: Boolean,
    val issue: IssueLinkDto? = null,
    @SerialName("from_agent") val fromAgent: Boolean = false,
    @SerialName("snoozed_until") val snoozedUntil: Long? = null
) {
    fun toModel() = Notice(
        id, noticeKind(kind), title, actorId, createdAt, read, issue?.toModel(), fromAgent, snoozedUntil
    )
}

@Serializable
internal data class ReadBody(val read: Boolean)

@Serializable
internal data class SnoozeBody(val until: Long?)

/** The server's numbers; 5 is unused and a newer one reads as "other". */
private fun noticeKind(value: Int) = when (value) {
    0 -> NoticeKind.Assigned
    1 -> NoticeKind.Mentioned
    2 -> NoticeKind.Status
    3 -> NoticeKind.Comment
    4 -> NoticeKind.Reminder
    6 -> NoticeKind.Reaction
    7 -> NoticeKind.Document
    else -> NoticeKind.Other
}
