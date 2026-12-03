/** Notifications pushed to the phone. */
package app.tavren.tracklet.model

enum class PushPlatform { Ios, Android }

/** Whether the person lets the app notify them. */
enum class PushPermission { Unasked, Granted, Denied }

/** What can be done about push notifications on this phone, for the workspace shown. */
enum class PushStatus {
    /** The phone or the server cannot. */
    Unavailable,

    /** The person has not been asked. */
    Unasked,
    On,

    /** Refused: only the phone's settings can change it. */
    Denied
}

/**
 * Which notifications are pushed: bit `n` for the kind the server numbers `n`. [slack] is what is
 * sent to the person in Slack, when Slack is connected to the workspace (null on older servers).
 */
data class PushPrefs(val kinds: Long = Long.MAX_VALUE, val slack: SlackPrefs? = null) {
    fun pushes(kind: NoticeKind): Boolean = kind.number?.let { kinds and (1L shl it) != 0L } == true

    fun toggled(kind: NoticeKind): PushPrefs = kind.number?.let { copy(kinds = kinds xor (1L shl it)) } ?: this
}

/**
 * The person's own notifications in Slack. Linking is done on the web or the desktop; the phone
 * switches them on or off (each kind is chosen on the web).
 */
data class SlackPrefs(val linked: Boolean, val account: String? = null, val kinds: Long = Long.MAX_VALUE) {
    val on: Boolean get() = kinds != 0L

    /** Off, or every kind (every bit set). */
    fun switched(): SlackPrefs = copy(kinds = if (on) 0L else -1L)
}
