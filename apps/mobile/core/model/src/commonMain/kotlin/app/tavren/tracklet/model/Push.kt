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

/** Which notifications are pushed: bit `n` for the kind the server numbers `n`. */
data class PushPrefs(val kinds: Long = Long.MAX_VALUE) {
    fun pushes(kind: NoticeKind): Boolean = kind.number?.let { kinds and (1L shl it) != 0L } == true

    fun toggled(kind: NoticeKind): PushPrefs = kind.number?.let { copy(kinds = kinds xor (1L shl it)) } ?: this
}
