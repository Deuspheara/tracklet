package app.tavren.tracklet.model

/** An issue waiting in a team's triage queue. */
data class WaitingIssue(
    val id: String,
    val identifier: String,
    val title: String,
    /** 0 none, 1 urgent, 2 high, 3 medium, 4 low. */
    val priority: Int,
    val stateId: String,
    /** Until when it was put off, in milliseconds; null when it waits to be looked at. */
    val snoozedUntil: Long?
)

/** A team's triage queue and the rule it runs by. */
data class TriageQueue(
    val enabled: Boolean,
    /** An issue needs a priority before it leaves the queue. */
    val requirePriority: Boolean,
    /** How many issues are put off, shown or not. */
    val snoozed: Int,
    val waiting: List<WaitingIssue>
)

/** What is decided about an issue in the queue. */
sealed interface TriageVerdict {
    data object Accept : TriageVerdict

    data object Decline : TriageVerdict

    /** Put off for `days`. */
    data class Snooze(val days: Long) : TriageVerdict
}

/** An issue that was archived or deleted, and when. */
data class PutAwayIssue(val id: String, val identifier: String, val title: String, val at: Long)

/** A project or a cycle that was archived, and when. */
data class PutAway(val id: String, val name: String, val at: Long)

/** What a team put away, which stays for `keptDays` before it is gone for good. */
data class TeamArchive(
    val keptDays: Int,
    val issues: List<PutAwayIssue>,
    val deleted: List<PutAwayIssue>,
    val projects: List<PutAway>,
    val cycles: List<PutAway>
) {
    val isEmpty: Boolean get() = issues.isEmpty() && deleted.isEmpty() && projects.isEmpty() && cycles.isEmpty()
}
