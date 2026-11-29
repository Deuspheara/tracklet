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
    val deleted: Boolean = false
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
