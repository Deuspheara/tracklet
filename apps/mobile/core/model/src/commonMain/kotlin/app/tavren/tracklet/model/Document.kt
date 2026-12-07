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
