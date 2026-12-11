package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** Everything an issue's page shows. */
@Serializable
data class IssueDetail(
    val issue: Issue,
    val description: Description = Description(),
    val parent: IssueLink? = null,
    val children: List<Issue> = emptyList(),
    val relations: List<Relation> = emptyList(),
    /** Oldest first. */
    val comments: List<Comment> = emptyList(),
    /** Oldest first. */
    val activity: List<Activity> = emptyList(),
    val reactions: List<Reaction> = emptyList(),
    val attachments: List<Attachment> = emptyList(),
    val codeLinks: List<CodeLink> = emptyList(),
    /** Where someone (an agent, mostly) works on the issue; oldest first. */
    val branches: List<IssueBranch> = emptyList(),
    /** The kept versions of the description, newest first. */
    val descriptionVersions: List<DescriptionVersion> = emptyList(),
    val deleted: Boolean = false,
    /** Whether you are told of what happens to the issue. */
    val subscribed: Boolean = false
)

/** `version` names the text an edit starts from. */
@Serializable
data class Description(val lines: List<Line> = emptyList(), val version: String = "")

@Serializable
data class Comment(
    val id: String,
    val authorId: String,
    val createdAt: Long,
    val lines: List<Line>,
    val parentId: String? = null,
    val reactions: List<Reaction> = emptyList(),
    /** Written here and not yet received by the server. */
    val pending: Boolean = false
)

@Serializable
data class Reaction(val emoji: String, val count: Int, val mine: Boolean)

/** Another issue, as far as naming it goes. */
@Serializable
data class IssueLink(val id: String, val identifier: String, val title: String, val stateId: String)

/** What the issue of the page is to the other one. */
@Serializable
enum class RelationKind { Blocks, BlockedBy, Related, DuplicateOf, DuplicatedBy }

@Serializable
data class Relation(val id: String, val kind: RelationKind, val issue: IssueLink)

/** One recorded change. `from` and `to` are the values as text. */
@Serializable
data class Activity(
    val id: String,
    val actorId: String,
    val actorName: String,
    val createdAt: Long,
    val field: String,
    val from: String? = null,
    val to: String? = null
)

@Serializable
data class Attachment(
    val id: String,
    val filename: String,
    val contentType: String,
    val size: Long,
    val createdAt: Long
)

/** A branch, pull request or commit that names the issue. */
@Serializable
data class CodeLink(val id: String, val title: String, val reference: String, val url: String)

/**
 * A branch someone works on the issue in, and how far it has got: `chipLabel` is the server's
 * words for it ("Uncommitted", "Pushed", "PR open", "Merged"...), decided by a linked pull or merge
 * request when there is one. `linkUrl` is that request, or the branch at the forge.
 */
@Serializable
data class IssueBranch(
    val id: String,
    val branch: String,
    val repo: String,
    val chip: String,
    val chipLabel: String,
    val userId: String,
    val updatedAt: Long,
    val linkUrl: String? = null
)

/** One version of an issue's description: a stretch of one person's edits. */
@Serializable
data class DescriptionVersion(
    val id: String,
    /** 1 for the oldest kept. */
    val number: Int,
    val authorId: String,
    val authorName: String,
    /** When the stretch of edits began and last went on. */
    val createdAt: Long,
    val updatedAt: Long,
    /** Lines added and removed since the version before. */
    val added: Int,
    val removed: Int
)

/** A version of the description and what changed from the version before, as the server drew it. */
@Serializable
data class DescriptionVersionDetail(val version: DescriptionVersion, val text: String, val hunks: List<DiffHunk>)

/** Changed lines with kept lines around them, numbered from 1 as in a unified diff. */
@Serializable
data class DiffHunk(
    val oldStart: Int,
    val oldLines: Int,
    val newStart: Int,
    val newLines: Int,
    val lines: List<DiffLine>
)

@Serializable
data class DiffLine(val change: DiffChange, val text: String)

enum class DiffChange { Kept, Added, Removed }
