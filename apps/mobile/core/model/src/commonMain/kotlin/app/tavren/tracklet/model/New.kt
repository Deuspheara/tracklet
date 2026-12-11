package app.tavren.tracklet.model

/** A project to make. Days are counted since 1970-01-01. */
data class NewProject(
    val name: String,
    val summary: String,
    val status: ProjectStatus,
    val leadId: String?,
    val startsOn: Long?,
    val targetOn: Long?,
    /** `#rrggbb`. */
    val color: String
)

/** An initiative to make. */
data class NewInitiative(
    val name: String,
    val summary: String,
    val status: InitiativeStatus,
    val ownerId: String?,
    val targetOn: Long?,
    /** `#rrggbb`. */
    val color: String
)

/** A cycle to make; the first and last days are part of it. */
data class NewCycle(
    val teamId: String,
    val number: Int,
    val name: String,
    val description: String,
    val startsOn: Long,
    val endsOn: Long
)

/** What a cycle is changed to; a `description` of null leaves what is written. */
data class CycleEdit(val name: String, val startsOn: Long, val endsOn: Long, val description: String?)

/** The colours a project or an initiative is offered, as on the desktop. */
val PlanColors = listOf(
    "#eb5757", "#f2994a", "#f2c94c", "#4cb782", "#26b5ce", "#4ea7fc",
    "#5f64d5", "#bb87fc", "#e5698d", "#95a2b3", "#8a8f98", "#c7a58c"
)
