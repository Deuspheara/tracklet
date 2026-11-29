/** What a person chooses for themself. */
package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** How the app looks; the system's way unless chosen. */
@Serializable
enum class ThemeChoice { System, Light, Dark }

/** What is mailed to a person besides arriving in their inbox, the same as on the web. */
@Serializable
data class MailPrefs(
    val enabled: Boolean = false,
    /** Fewer mails, sent after a while. */
    val digest: Boolean = false,
    /** Which notifications: bit `n` for the kind the server numbers `n`. */
    val kinds: Int = DEFAULT_KINDS
) {
    fun mails(kind: NoticeKind): Boolean = kind.number?.let { kinds and (1 shl it) != 0 } == true

    fun toggled(kind: NoticeKind): MailPrefs = kind.number?.let { copy(kinds = kinds xor (1 shl it)) } ?: this

    companion object {
        /** Assignments, mentions and reminders, the server's own default. */
        const val DEFAULT_KINDS = 1 or (1 shl 1) or (1 shl 4)
    }
}

/** The server's number of a kind of notification; none for what it has no number for. */
val NoticeKind.number: Int?
    get() = when (this) {
        NoticeKind.Assigned -> 0
        NoticeKind.Mentioned -> 1
        NoticeKind.Status -> 2
        NoticeKind.Comment -> 3
        NoticeKind.Reminder -> 4
        NoticeKind.Reaction -> 6
        NoticeKind.Document -> 7
        NoticeKind.Other -> null
    }
