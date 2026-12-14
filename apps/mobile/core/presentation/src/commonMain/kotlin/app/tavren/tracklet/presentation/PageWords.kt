/** What an issue's page, its editors and a project's page offer and how they say it. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.RelationKind

/** A reaction that is offered, with what it is called. */
data class Emoji(val sign: String, val name: String)

/** The emoji offered, as on the web. */
val offeredEmoji: List<Emoji>
    get() = listOf(
        Emoji("👍", SharedWords.emojiThumbsUp),
        Emoji("👎", SharedWords.emojiThumbsDown),
        Emoji("❤️", SharedWords.emojiHeart),
        Emoji("🎉", SharedWords.emojiCelebrate),
        Emoji("😄", SharedWords.emojiSmile),
        Emoji("👀", SharedWords.emojiEyes),
        Emoji("🚀", SharedWords.emojiRocket),
        Emoji("✅", SharedWords.emojiDone)
    )

fun RelationKind.title(): String = when (this) {
    RelationKind.Blocks -> SharedWords.relationBlocks
    RelationKind.BlockedBy -> SharedWords.relationBlockedBy
    RelationKind.Related -> SharedWords.relationRelated
    RelationKind.DuplicateOf -> SharedWords.relationDuplicateOf
    RelationKind.DuplicatedBy -> SharedWords.relationDuplicatedBy
}

/** The relations that can be made here: "duplicated by" is said from the other issue. */
val offeredRelations = RelationKind.entries - RelationKind.DuplicatedBy

/** The properties of `issue` that are not set and have no place of their own. */
fun unset(issue: Issue): List<IssueProperty> = listOfNotNull(
    IssueProperty.Agent.takeIf { issue.delegateId == null },
    IssueProperty.Labels.takeIf { issue.labelIds.isEmpty() },
    IssueProperty.Project.takeIf { issue.projectId == null },
    // A milestone is one of the project's.
    IssueProperty.Milestone.takeIf { issue.projectId != null && issue.milestoneId == null },
    IssueProperty.Cycle.takeIf { issue.cycleId == null },
    IssueProperty.Estimate.takeIf { issue.estimate == null },
    IssueProperty.Due.takeIf { issue.dueOn == null }
)

private const val KILO = 1024L
private const val TEN = 10L

/** A file's size, roughly. */
fun fileSize(bytes: Long): String = when {
    bytes < KILO -> SharedWords.fileBytes(bytes)
    bytes < KILO * KILO -> SharedWords.fileKilobytes(bytes / KILO)
    bytes < KILO * KILO * KILO -> SharedWords.fileMegabytes(bytes / (KILO * KILO))
    else -> SharedWords.fileGigabytes(tenths(bytes, KILO * KILO * KILO))
}

/** `bytes` in `unit`s with one decimal at most, "20" rather than "20.0". */
private fun tenths(bytes: Long, unit: Long): String {
    val tenths = bytes * TEN / unit
    val whole = tenths / TEN
    val rest = tenths % TEN
    return if (rest == 0L) "$whole" else "$whole${SharedWords.decimalPoint}$rest"
}

/** What a button of the editor's bar makes of a line. */
fun LineKind.said(): String = when (this) {
    LineKind.Heading2 -> SharedWords.blockHeading
    LineKind.Bullet -> SharedWords.blockBullet
    LineKind.Numbered -> SharedWords.blockNumbered
    LineKind.Todo -> SharedWords.blockTodo
    LineKind.Quote -> SharedWords.blockQuote
    else -> SharedWords.blockCode
}

/** "Feb 1 → Apr 6", or whichever end is set. */
fun projectDates(project: ProjectInfo, today: Long = today()): String? {
    val start = project.startOn?.let { formatDay(it, today) }
    val target = project.targetOn?.let { formatDay(it, today) }
    return when {
        start != null && target != null -> "$start → $target"
        start != null -> SharedWords.datesStarts(start)
        target != null -> SharedWords.datesTarget(target)
        else -> null
    }
}

/** A kind of notification a person can choose to hear of: what it is called and when it comes. */
data class NoticeChoice(val kind: NoticeKind, val title: String, val detail: String)

/** How the settings speak of Slack (ADR 0032). */
object SlackWords {
    const val TITLE = "Slack"
    val toggle: String get() = SharedWords.slackSwitch
    val unlinked: String get() = SharedWords.slackUnlinked

    fun linked(account: String?): String = account?.let { SharedWords.slackLinkedAs(it) } ?: SharedWords.slackLinked
}

/** The kinds the settings offer, by mail and on the phone. */
val noticeChoices: List<NoticeChoice>
    get() = listOf(
        NoticeChoice(NoticeKind.Assigned, SharedWords.kindAssigned, SharedWords.whenAssigned),
        NoticeChoice(NoticeKind.Mentioned, SharedWords.kindMentioned, SharedWords.whenMentioned),
        NoticeChoice(NoticeKind.Status, SharedWords.kindStatus, SharedWords.whenStatus),
        NoticeChoice(NoticeKind.Comment, SharedWords.offeredComment, SharedWords.whenComment),
        NoticeChoice(NoticeKind.Reminder, SharedWords.kindReminder, SharedWords.whenReminder),
        NoticeChoice(NoticeKind.Reaction, SharedWords.kindReaction, SharedWords.whenReaction),
        NoticeChoice(NoticeKind.Document, SharedWords.offeredDocument, SharedWords.whenDocument)
    )
