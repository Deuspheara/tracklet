/** Deleting one's own account as `/api/web/account/deletion` writes it. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.Fate
import app.tavren.tracklet.model.Goes
import app.tavren.tracklet.model.WorkspaceFate
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
internal data class DeletionPreviewDto(
    val email: String,
    val workspaces: List<WorkspaceOutcomeDto>,
    val goes: GoesDto,
    @SerialName("deleted_name") val deletedName: String,
    @SerialName("workspace_deletion_supported") val workspaceDeletionSupported: Boolean
) {
    fun toModel() = DeletionPreview(
        email = email,
        workspaces = workspaces.map { it.toModel() },
        goes = Goes(goes.sessions, goes.devices, goes.apiKeys, goes.connectedApps),
        deletedName = deletedName,
        workspaceDeletionSupported = workspaceDeletionSupported
    )
}

@Serializable
internal data class WorkspaceOutcomeDto(
    val id: String,
    val slug: String,
    val name: String,
    val outcome: String,
    @SerialName("other_members") val otherMembers: Long,
    @SerialName("personal_rows") val personalRows: Int
) {
    fun toModel() = WorkspaceFate(
        id = id,
        name = name,
        slug = slug,
        // An outcome this version does not know keeps the account: the server will say why.
        fate = when (outcome) {
            "leave" -> Fate.Leave
            "deleted_with_you" -> Fate.DeletedWithYou
            else -> Fate.HandoverNeeded
        },
        otherMembers = otherMembers,
        personalRows = personalRows
    )
}

@Serializable
internal data class GoesDto(
    val sessions: Long,
    val devices: Long,
    @SerialName("api_keys") val apiKeys: Long,
    @SerialName("connected_apps") val connectedApps: Long
)

@Serializable
internal data class DeleteAccountBody(
    val code: String,
    @SerialName("delete_workspaces") val deleteWorkspaces: List<String>
)

@Serializable
internal data class DeletionRefusedAnswer(val error: String, val reason: String, val preview: DeletionPreviewDto) {
    fun refusal(): DeletionRefusal = when (reason) {
        "handover_needed" -> DeletionRefusal.HandoverNeeded

        "workspace_deletion_unsupported" -> DeletionRefusal.WorkspaceDeletionUnsupported

        "in_progress" -> DeletionRefusal.InProgress

        // Whatever else: look again at what the server now says.
        else -> DeletionRefusal.PreviewChanged
    }
}
