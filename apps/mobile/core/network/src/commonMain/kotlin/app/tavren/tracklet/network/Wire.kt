/** The JSON of `/api/web` (`apps/web/openapi.json`) and its translation to the app's types. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Cycle
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.RestoreQuestion
import app.tavren.tracklet.model.Session
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Team
import app.tavren.tracklet.model.WorkflowState
import app.tavren.tracklet.model.WorkspaceRef
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

@Serializable
internal data class EmailBody(val email: String, val device: String? = null)

/** `app` makes the mail speak to this phone app and open it. */
@Serializable
internal data class CodeMailBody(val email: String, val app: String)

@Serializable
internal data class LinkBody(val token: String, val device: String? = null)

@Serializable
internal data class LinkOwnerAnswer(val email: String)

@Serializable
internal data class CodeBody(val email: String, val code: String, val device: String? = null)

@Serializable
internal data class QuestionAnswer(val question: String, val options: JsonObject) {
    /** The phone takes what WebAuthn wraps in `publicKey`. */
    fun toModel() = RestoreQuestion(question, (options["publicKey"] ?: options).toString())
}

@Serializable
internal data class NewRestoreKeyBody(val question: String, val credential: JsonObject)

@Serializable
internal data class RestoreBody(val question: String, val credential: JsonObject, val device: String)

@Serializable
internal data class ErrorAnswer(val error: String)

@Serializable
internal data class AuthOptionsAnswer(
    @SerialName("dev_sign_in") val devSignIn: Boolean,
    @SerialName("digit_codes") val digitCodes: Boolean = false
)

@Serializable
internal data class SessionAnswer(
    val account: AccountDto,
    val workspaces: List<WorkspaceDto>,
    /** Only in the answer to a sign-in that named a device. */
    val token: String? = null
) {
    fun toModel() = Session(
        account = Account(account.id, account.name, account.email),
        workspaces = workspaces.map { WorkspaceRef(it.id, it.name, it.slug) }
    )
}

@Serializable
internal data class DeviceDto(
    val id: String,
    val name: String,
    @SerialName("created_at") val createdAt: Long,
    val current: Boolean,
    @SerialName("used_at") val usedAt: Long? = null
) {
    fun toModel() = Device(id, name, createdAt, usedAt, current)
}

@Serializable
internal data class AccountDto(val id: String, val name: String, val email: String)

@Serializable
internal data class WorkspaceDto(val id: String, val name: String, val slug: String)

@Serializable
internal data class BlockedDto(@SerialName("user_id") val userId: String, val name: String)

@Serializable
internal data class DirectoryAnswer(
    @SerialName("workspace_id") val workspaceId: String,
    val name: String,
    val me: MeDto,
    val teams: List<TeamDto>,
    val users: List<PersonDto>,
    val labels: List<LabelDto> = emptyList(),
    val projects: List<ProjectDto> = emptyList(),
    val cycles: List<CycleDto> = emptyList()
) {
    fun toModel() = Directory(
        workspaceId = workspaceId,
        workspaceName = name,
        myId = me.userId,
        teams = teams.map { team ->
            Team(
                id = team.id,
                key = team.key,
                name = team.name,
                memberIds = team.memberIds,
                states = team.states.map { WorkflowState(it.id, it.name, stateKind(it.kind)) },
                color = team.color,
                estimateScale = team.estimateScale
            )
        },
        people = users.map {
            Person(
                it.id,
                it.name,
                it.color,
                it.isAgent,
                Companions.knownLook(it.avatar?.character, it.avatar?.face, it.id, it.isAgent),
                blocked = it.blocked,
                // A server from before roles were sent names none: nobody has left then.
                isMember = it.role != null || users.none { user -> user.role != null }
            )
        },
        labels = labels.map { Label(it.id, it.name, it.color, it.teamId) },
        projects = projects.map { Project(it.id, it.name, it.color, Companions.knownIcon(it.icon, it.id)) },
        cycles = cycles.map { Cycle(it.id, it.teamId, it.number, it.name, it.startsOn, it.endsOn) },
        myRole = me.role
    )
}

@Serializable
internal data class MeDto(@SerialName("user_id") val userId: String, val role: Int? = null)

@Serializable
internal data class TeamDto(
    val id: String,
    val key: String,
    val name: String,
    @SerialName("member_ids") val memberIds: List<String>,
    val states: List<StateDto>,
    val color: String? = null,
    @SerialName("estimate_scale") val estimateScale: Int = 0
)

@Serializable
internal data class StateDto(val id: String, val name: String, val kind: Int)

@Serializable
internal data class PersonDto(
    val id: String,
    val name: String,
    val color: String,
    @SerialName("is_agent") val isAgent: Boolean,
    /** Resolved by the server, which a server from before the avatars leaves out. */
    val avatar: AvatarDto? = null,
    /** Whether the person signed in blocked them. */
    val blocked: Boolean = false,
    /** Workspace role; absent for someone who left. */
    val role: Int? = null
)

@Serializable
internal data class AvatarDto(val character: String, val face: String, val color: String)

@Serializable
internal data class LabelDto(
    val id: String,
    val name: String,
    val color: String,
    @SerialName("team_id") val teamId: String? = null
)

@Serializable
internal data class ProjectDto(val id: String, val name: String, val color: String, val icon: String? = null)

@Serializable
internal data class CycleDto(
    val id: String,
    @SerialName("team_id") val teamId: String,
    val number: Int,
    val name: String,
    @SerialName("starts_on") val startsOn: Long,
    @SerialName("ends_on") val endsOn: Long
)

/** A number a newer server adds reads as the neutral value, so that old apps keep working. */
private fun stateKind(value: Int) = StateKind.entries.getOrElse(value) { StateKind.Backlog }
