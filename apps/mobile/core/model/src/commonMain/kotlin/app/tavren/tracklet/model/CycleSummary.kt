package app.tavren.tracklet.model

/** A cycle with how far along it is, as the server counts it. Days are counted since 1970-01-01. */
data class CycleSummary(
    val id: String,
    val teamId: String,
    val number: Int,
    val name: String,
    /** What the cycle is for; empty when unsaid. */
    val description: String,
    val startsOn: Long,
    val endsOn: Long,
    /** Issues, canceled ones aside. */
    val progress: Progress,
    /** Issues being worked on. */
    val started: Int,
    /** The estimates of those issues, summed. */
    val points: Progress
) {
    /** Its name, or its number when it has none. */
    val title: String get() = name.ifBlank { "Cycle $number" }
}

/** Where the unfinished issues of a cycle went. */
data class RolledOver(val cycleId: String, val name: String, val moved: Int)
