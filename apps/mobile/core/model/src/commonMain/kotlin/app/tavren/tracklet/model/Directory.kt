package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** What every screen needs to name things: teams and their statuses, people, labels and plans. */
@Serializable
data class Directory(
    val workspaceId: String,
    val workspaceName: String,
    val myId: String,
    val teams: List<Team>,
    val people: List<Person>,
    val labels: List<Label> = emptyList(),
    val projects: List<Project> = emptyList(),
    val cycles: List<Cycle> = emptyList(),
    /** The signed-in person's role in the workspace; null when the server did not say. */
    val myRole: Int? = null
) {
    private val peopleById by lazy { people.associateBy { it.id } }
    private val teamsById by lazy { teams.associateBy { it.id } }
    private val statesById by lazy { teams.flatMap { it.states }.associateBy { it.id } }
    private val labelsById by lazy { labels.associateBy { it.id } }
    private val projectsById by lazy { projects.associateBy { it.id } }

    fun person(id: String?): Person? = id?.let(peopleById::get)

    /**
     * Whom a picker offers: not someone who has left, who keeps their name on their past work.
     * `keeping` are those already chosen, so that they can still be seen and taken off.
     */
    fun members(keeping: Collection<String?> = emptyList()): List<Person> =
        people.filter { it.isMember || it.id in keeping }

    /**
     * Whether to offer deleting what `creatorId` made: a member deletes only their own, an admin
     * anything. The server decides; this spares offering what it would refuse.
     */
    fun mayDelete(creatorId: String): Boolean =
        myRole == null || myRole >= ROLE_ADMIN || (creatorId.isNotEmpty() && creatorId == myId)

    /** Whether what `authorId` wrote can be reported: anything but one's own. */
    fun mayReport(authorId: String): Boolean = authorId.isNotEmpty() && authorId != myId

    /** `authorId` as someone to block: another person, not blocked yet. Agents cannot be. */
    fun blockable(authorId: String): Person? =
        person(authorId)?.takeIf { mayReport(authorId) && !it.isAgent && !it.blocked }

    fun team(id: String?): Team? = id?.let(teamsById::get)

    fun state(id: String): WorkflowState? = statesById[id]

    fun label(id: String): Label? = labelsById[id]

    fun project(id: String?): Project? = id?.let(projectsById::get)

    fun cycle(id: String?): Cycle? = cycles.firstOrNull { it.id == id }

    /** The teams the person is in, or every team they can read when they are in none. */
    val myTeams: List<Team>
        get() = teams.filter { myId in it.memberIds }.ifEmpty { teams }
}

private const val ROLE_ADMIN = 2

@Serializable
data class Team(
    val id: String,
    val key: String,
    val name: String,
    val memberIds: List<String>,
    /** In workflow order. */
    val states: List<WorkflowState>,
    /** `#rrggbb`, when the team chose one. */
    val color: String? = null,
    /** Which numbers an estimate is chosen from; 0 for none. */
    val estimateScale: Int = 0
) {
    /** The status a new issue starts in, as the server chooses it: the first "todo". */
    val startingState: WorkflowState?
        get() = states.firstOrNull { it.kind == StateKind.Todo } ?: states.firstOrNull()
}

@Serializable
data class WorkflowState(val id: String, val name: String, val kind: StateKind)

/** What a status means, whatever a team calls it. The order is the server's numbering. */
@Serializable
enum class StateKind { Backlog, Todo, Started, Done, Canceled }

@Serializable
data class Person(
    val id: String,
    val name: String,
    /** `#rrggbb`, chosen by the server. */
    val color: String,
    val isAgent: Boolean,
    /** What it is drawn with; the server's default until the person chooses. */
    val look: AvatarLook = Companions.look(id, isAgent),
    /** Blocked by the signed-in person: what they write is hidden. */
    val blocked: Boolean = false,
    /** Still has a membership of the workspace. */
    val isMember: Boolean = true
)

/** A label of one team, or of the whole workspace when `teamId` is null. */
@Serializable
data class Label(val id: String, val name: String, val color: String, val teamId: String? = null)

@Serializable
data class Project(
    val id: String,
    val name: String,
    val color: String,
    /** A Phosphor name from [Companions.icons]; the server's default until someone chooses. */
    val icon: String = Companions.icon(id)
)

/** Days are counted since 1970-01-01. */
@Serializable
data class Cycle(
    val id: String,
    val teamId: String,
    val number: Int,
    val name: String,
    val startsOn: Long,
    val endsOn: Long
) {
    /** Its name, or its number when it has none. */
    val title: String get() = name.ifBlank { "Cycle $number" }
}
