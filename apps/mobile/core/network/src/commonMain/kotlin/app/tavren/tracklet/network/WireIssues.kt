/** Issues, their pages and their text as `/api/web` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Activity
import app.tavren.tracklet.model.Attachment
import app.tavren.tracklet.model.CodeLink
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.DescriptionVersion
import app.tavren.tracklet.model.DescriptionVersionDetail
import app.tavren.tracklet.model.DiffChange
import app.tavren.tracklet.model.DiffHunk
import app.tavren.tracklet.model.DiffLine
import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightPart
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.InsightSegment
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueBranch
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssueLink
import app.tavren.tracklet.model.IssuePage
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.Reaction
import app.tavren.tracklet.model.Relation
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.TrendUnit
import app.tavren.tracklet.model.paragraphs
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

@Serializable
internal data class IssuePageAnswer(
    val items: List<IssueDto>,
    val groups: List<GroupDto>,
    val total: Int,
    @SerialName("next_cursor") val nextCursor: String? = null
) {
    fun toModel() = IssuePage(
        issues = items.map { it.toModel() },
        groups = groups.map { IssueGroup(it.name, it.stateIds, it.count, it.value) },
        total = total,
        nextCursor = nextCursor
    )
}

@Serializable
internal data class IssueDto(
    val id: String,
    val identifier: String,
    val title: String,
    @SerialName("team_id") val teamId: String,
    @SerialName("state_id") val stateId: String,
    val priority: Int,
    @SerialName("assignee_id") val assigneeId: String? = null,
    @SerialName("delegate_agent_id") val delegateId: String? = null,
    @SerialName("creator_id") val creatorId: String = "",
    @SerialName("label_ids") val labelIds: List<String> = emptyList(),
    @SerialName("project_id") val projectId: String? = null,
    @SerialName("cycle_id") val cycleId: String? = null,
    @SerialName("milestone_id") val milestoneId: String? = null,
    val estimate: Int? = null,
    @SerialName("due_on") val dueOn: Long? = null,
    @SerialName("parent_id") val parentId: String? = null,
    @SerialName("created_at") val createdAt: Long = 0,
    @SerialName("updated_at") val updatedAt: Long = 0,
    @SerialName("sub_issues") val subIssues: ProgressDto = ProgressDto()
) {
    fun toModel() = Issue(
        id = id,
        identifier = identifier,
        title = title,
        teamId = teamId,
        stateId = stateId,
        priority = priority(priority),
        assigneeId = assigneeId,
        delegateId = delegateId,
        creatorId = creatorId,
        labelIds = labelIds,
        projectId = projectId,
        cycleId = cycleId,
        milestoneId = milestoneId,
        estimate = estimate,
        dueOn = dueOn,
        parentId = parentId,
        createdAt = createdAt,
        updatedAt = updatedAt,
        subIssues = Progress(subIssues.done, subIssues.total)
    )
}

@Serializable
internal data class ProgressDto(val done: Int = 0, val total: Int = 0)

@Serializable
internal data class GroupDto(
    val name: String,
    @SerialName("state_ids") val stateIds: List<String>,
    val count: Int,
    val value: String? = null
)

@Serializable
internal data class IssueDetailAnswer(
    val issue: IssueDto,
    val description: DescriptionDto = DescriptionDto(),
    val parent: IssueLinkDto? = null,
    val children: List<IssueDto> = emptyList(),
    val relations: List<RelationDto> = emptyList(),
    val comments: List<CommentDto> = emptyList(),
    val activity: List<ActivityDto> = emptyList(),
    val reactions: List<ReactionDto> = emptyList(),
    val attachments: List<AttachmentDto> = emptyList(),
    @SerialName("code_links") val codeLinks: List<CodeLinkDto> = emptyList(),
    // A server before TRK-208 sends none.
    val branches: List<BranchDto> = emptyList(),
    // A server before TRK-209 sends none.
    @SerialName("description_versions") val descriptionVersions: List<DescriptionVersionDto> = emptyList(),
    val deleted: Boolean = false,
    val subscription: SubscriptionDto = SubscriptionDto()
) {
    fun toModel() = IssueDetail(
        issue = issue.toModel(),
        description = description.toModel(),
        parent = parent?.toModel(),
        children = children.map { it.toModel() },
        // A kind of relation a newer server adds is left out rather than named wrongly.
        relations = relations.mapNotNull { it.toModel() },
        comments = comments.map { it.toModel() },
        activity = activity.map {
            Activity(it.id, it.actorId, it.actorName, it.createdAt, it.field, it.from, it.to)
        },
        reactions = reactions.map { it.toModel() },
        attachments = attachments.map {
            Attachment(it.id, it.filename, it.contentType, it.size, it.createdAt)
        },
        codeLinks = codeLinks.map { CodeLink(it.id, it.title, it.reference, it.url) },
        branches = branches.map {
            IssueBranch(it.id, it.branch, it.repo, it.chip, it.chipLabel, it.userId, it.updatedAt, it.linkUrl)
        },
        descriptionVersions = descriptionVersions.map { it.toModel() },
        deleted = deleted,
        subscribed = subscription.subscribed
    )
}

@Serializable
internal data class SubscriptionDto(val subscribed: Boolean = false)

@Serializable
internal data class DescriptionDto(val lines: List<LineDto> = emptyList(), val version: String = "") {
    fun toModel() = Description(lines.map { it.toModel() }, version)
}

@Serializable
internal data class LineDto(val kind: String, val spans: List<SpanDto> = emptyList(), val indent: Int = 0) {
    fun toModel() = Line(
        kind = LineKind.entries.firstOrNull { it.name.equals(kind, ignoreCase = true) } ?: LineKind.Paragraph,
        spans = spans.map { Span(it.text, it.bold, it.italic, it.code, it.strike, it.link, it.mention) },
        indent = indent
    )
}

@Serializable
internal data class SpanDto(
    val text: String,
    val bold: Boolean = false,
    val italic: Boolean = false,
    val code: Boolean = false,
    val strike: Boolean = false,
    val link: String? = null,
    val mention: String? = null
)

internal fun Line.toDto() = LineDto(
    kind = kind.name.lowercase(),
    spans = spans.map { SpanDto(it.text, it.bold, it.italic, it.code, it.strike, it.link, it.mention) },
    indent = indent
)

@Serializable
internal data class IssueLinkDto(
    val id: String,
    val identifier: String,
    val title: String,
    @SerialName("state_id") val stateId: String
) {
    fun toModel() = IssueLink(id, identifier, title, stateId)
}

@Serializable
internal data class RelationDto(val id: String, val kind: String, val issue: IssueLinkDto) {
    fun toModel(): Relation? {
        val name = kind.replace("_", "")
        val known = RelationKind.entries.firstOrNull { it.name.equals(name, ignoreCase = true) }
        return known?.let { Relation(id, it, issue.toModel()) }
    }
}

@Serializable
internal data class CommentDto(
    val id: String,
    @SerialName("author_id") val authorId: String,
    @SerialName("created_at") val createdAt: Long,
    val lines: List<LineDto>,
    @SerialName("parent_id") val parentId: String? = null,
    val reactions: List<ReactionDto> = emptyList()
) {
    fun toModel() = Comment(
        id,
        authorId,
        createdAt,
        lines.map { it.toModel() },
        parentId,
        reactions.map { it.toModel() }
    )
}

@Serializable
internal data class ReactionDto(val emoji: String, val count: Int, val mine: Boolean) {
    fun toModel() = Reaction(emoji, count, mine)
}

@Serializable
internal data class ActivityDto(
    val id: String,
    @SerialName("actor_id") val actorId: String,
    @SerialName("actor_name") val actorName: String,
    @SerialName("created_at") val createdAt: Long,
    val field: String,
    val from: String? = null,
    val to: String? = null
)

@Serializable
internal data class AttachmentDto(
    val id: String,
    val filename: String,
    @SerialName("content_type") val contentType: String,
    val size: Long,
    @SerialName("created_at") val createdAt: Long
)

@Serializable
internal data class DescriptionVersionDto(
    val id: String,
    val number: Int,
    @SerialName("author_id") val authorId: String,
    @SerialName("author_name") val authorName: String,
    @SerialName("created_at") val createdAt: Long,
    @SerialName("updated_at") val updatedAt: Long,
    val added: Int,
    val removed: Int
) {
    fun toModel() = DescriptionVersion(id, number, authorId, authorName, createdAt, updatedAt, added, removed)
}

@Serializable
internal data class DescriptionVersionDetailDto(
    val version: DescriptionVersionDto,
    val text: String,
    val hunks: List<DiffHunkDto>
) {
    fun toModel() = DescriptionVersionDetail(version.toModel(), text, hunks.map { it.toModel() })
}

@Serializable
internal data class DiffHunkDto(
    @SerialName("old_start") val oldStart: Int,
    @SerialName("old_lines") val oldLines: Int,
    @SerialName("new_start") val newStart: Int,
    @SerialName("new_lines") val newLines: Int,
    val lines: List<DiffLineDto>
) {
    fun toModel() = DiffHunk(oldStart, oldLines, newStart, newLines, lines.map { it.toModel() })
}

@Serializable
internal data class DiffLineDto(val change: String, val text: String) {
    // A kind of change a newer server adds reads as kept: the line is still shown.
    fun toModel() = DiffLine(
        when (change) {
            "added" -> DiffChange.Added
            "removed" -> DiffChange.Removed
            else -> DiffChange.Kept
        },
        text
    )
}

@Serializable
internal data class CodeLinkDto(val id: String, val title: String, val reference: String, val url: String)

@Serializable
internal data class BranchDto(
    val id: String,
    val branch: String,
    val repo: String = "",
    val chip: String,
    @SerialName("chip_label") val chipLabel: String,
    @SerialName("user_id") val userId: String,
    @SerialName("updated_at") val updatedAt: Long = 0,
    @SerialName("link_url") val linkUrl: String? = null
)

@Serializable
internal data class NewIssueBody(
    val id: String? = null,
    @SerialName("team_id") val teamId: String,
    val title: String,
    val description: List<LineDto>? = null,
    @SerialName("state_id") val stateId: String? = null,
    val priority: Int? = null,
    @SerialName("assignee_id") val assigneeId: String? = null,
    @SerialName("delegate_agent_id") val delegateId: String? = null,
    @SerialName("label_ids") val labelIds: List<String>? = null,
    @SerialName("project_id") val projectId: String? = null,
    @SerialName("parent_id") val parentId: String? = null,
    val estimate: Int? = null,
    @SerialName("due_on") val dueOn: Long? = null,
    @SerialName("sub_issues") val subIssues: List<String>? = null
)

internal fun NewIssue.toBody() = NewIssueBody(
    id = id.ifEmpty { null },
    teamId = teamId,
    title = title,
    description = lines.ifEmpty { if (description.isBlank()) emptyList() else paragraphs(description) }
        .map { it.toDto() }
        .ifEmpty { null },
    stateId = stateId,
    priority = priority.ordinal.takeIf { it > 0 },
    assigneeId = assigneeId,
    delegateId = delegateId,
    labelIds = labelIds.ifEmpty { null },
    projectId = projectId,
    parentId = parentId,
    estimate = estimate,
    dueOn = dueOn,
    subIssues = subIssues.ifEmpty { null }
)

@Serializable
internal data class NewCommentBody(
    val id: String,
    val lines: List<LineDto>,
    @SerialName("parent_id") val parentId: String? = null
)

@Serializable
internal data class RankBody(val others: List<String>, val index: Int)

@Serializable
internal data class CommentEditBody(val lines: List<LineDto>)

@Serializable
internal data class DescriptionBody(val lines: List<LineDto>, @SerialName("base_version") val baseVersion: String)

@Serializable
internal data class ConflictAnswer(val current: DescriptionDto)

@Serializable
internal data class ReactionBody(val emoji: String, @SerialName("comment_id") val commentId: String? = null)

/**
 * The change as the server reads it: only the field that changes, with an explicit `null` to
 * clear it.
 */
internal fun IssueEdit.toBody(): JsonObject {
    fun of(value: String?): JsonElement = value?.let { JsonPrimitive(it) } ?: JsonNull
    fun of(value: Number?): JsonElement = value?.let { JsonPrimitive(it) } ?: JsonNull
    val field: Pair<String, JsonElement> = when (this) {
        is IssueEdit.Title -> "title" to of(title)
        is IssueEdit.State -> "state_id" to of(stateId)
        is IssueEdit.SetPriority -> "priority" to of(priority.ordinal)
        is IssueEdit.Assignee -> "assignee_id" to of(userId)
        is IssueEdit.Delegate -> "delegate_agent_id" to of(agentId)
        is IssueEdit.Labels -> "label_ids" to JsonArray(labelIds.map { JsonPrimitive(it) })
        is IssueEdit.InProject -> "project_id" to of(projectId)
        is IssueEdit.InCycle -> "cycle_id" to of(cycleId)
        is IssueEdit.Estimate -> "estimate" to of(points)
        is IssueEdit.Due -> "due_on" to of(day)
        is IssueEdit.Parent -> "parent_id" to of(parentId)
        is IssueEdit.Milestone -> error("a milestone is written as its own row")
    }
    return JsonObject(mapOf(field))
}

internal fun priority(value: Int) = Priority.entries.getOrElse(value) { Priority.None }

@Serializable
internal data class InsightsAnswer(
    val issues: Int,
    val value: Double,
    val bars: List<BarDto>,
    val segments: List<SegmentDto>,
    val period: String,
    val trend: List<PeriodDto>
) {
    @Serializable
    data class BarDto(val key: String, val name: String, val value: Double, val issues: Int, val parts: List<PartDto>)

    @Serializable
    data class PartDto(val key: String, val value: Double, val issues: Int)

    @Serializable
    data class SegmentDto(val key: String, val name: String)

    @Serializable
    data class PeriodDto(val start: Long, val created: Int, val completed: Int)

    fun toModel() = Insights(
        issues = issues,
        value = value,
        bars = bars.map { bar ->
            InsightBar(
                bar.key,
                bar.name,
                bar.value,
                bar.issues,
                bar.parts.map {
                    InsightPart(it.key, it.value, it.issues)
                }
            )
        },
        segments = segments.map { InsightSegment(it.key, it.name) },
        unit = when (period) {
            "day" -> TrendUnit.Day
            "month" -> TrendUnit.Month
            else -> TrendUnit.Week
        },
        trend = trend.map { InsightPeriod(it.start, it.created, it.completed) }
    )
}
