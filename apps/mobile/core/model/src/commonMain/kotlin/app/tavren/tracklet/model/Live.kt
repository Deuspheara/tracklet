package app.tavren.tracklet.model

/** Rows that changed on the server, as far as it can list them. */
data class Changes(
    /** The point of the server's log these cover; null from a server that does not say. */
    val cursor: Long?,
    /** The kinds of rows that changed, as the server names them. */
    val models: Set<String> = emptySet(),
    /** The rows of each kind that are gone, or out of the reader's sight. */
    val removed: Map<String, List<String>> = emptyMap(),
    /** The issues these rows belong to; null when any issue may be one of them. */
    val issues: List<String>? = null
)

/** What a server says while it is listened to. */
sealed interface LiveEvent {
    /**
     * The stream has started. `resumed`: everything since the point asked from has been told, so
     * what was read before it still holds.
     */
    data class Ready(val cursor: Long?, val resumed: Boolean) : LiveEvent

    data class Changed(val changes: Changes) : LiveEvent

    /** What changed cannot be listed: all that was read may be old. */
    data class Resync(val cursor: Long?) : LiveEvent
}
