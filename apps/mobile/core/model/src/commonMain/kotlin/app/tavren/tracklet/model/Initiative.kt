package app.tavren.tracklet.model

/** How an initiative stands. The order is the server's numbering. */
enum class InitiativeStatus(val label: String) {
    Planned("Planned"),
    Active("Active"),
    Completed("Completed"),
    Proposed("Proposed"),
    Canceled("Canceled")
}

/** A goal above projects. Days are counted since 1970-01-01. */
data class Initiative(
    val id: String,
    val name: String,
    val summary: String,
    val description: String,
    val status: InitiativeStatus,
    val ownerId: String?,
    val targetOn: Long?,
    /** The initiative this one is under, if it is a sub-initiative. */
    val parentId: String?,
    val projectIds: List<String>,
    /** The latest first. */
    val updates: List<ProjectUpdate>
) {
    /** How it goes, from its latest update. */
    val health: Health? get() = updates.firstOrNull()?.health
}
