package app.tavren.tracklet.model

/** A page of text of the workspace, a team, a project or an issue. Days and moments are in milliseconds. */
data class Document(
    val id: String,
    val title: String,
    val teamId: String? = null,
    val projectId: String? = null,
    val issueId: String? = null,
    val creatorId: String = "",
    val createdAt: Long = 0,
    /** A page to copy from, not to read. */
    val template: Boolean = false,
    /** What it says, and the version an edit starts from. */
    val text: Description = Description()
)

/** A comment on a passage of a document, or a reply to one. `offset` is where the quote began, in characters. */
data class DocumentComment(
    val id: String,
    val authorId: String,
    val parentId: String? = null,
    val quote: String = "",
    val offset: Long = 0,
    val body: String,
    /** When the thread was settled; null while it is open. */
    val resolvedAt: Long? = null,
    val createdAt: Long = 0
)

/** What a document held after a stretch of somebody's edits. */
data class DocumentVersion(
    val id: String,
    val title: String,
    val authorId: String,
    val createdAt: Long,
    val text: Description
)
