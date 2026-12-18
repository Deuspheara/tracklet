/** What the page that deletes the account says, the same on both phones. */
package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.WorkspaceFate
import app.tavren.tracklet.presentation.SharedWords

object DeletionWords {
    private const val SERVER_DELETED_NAME = "Deleted user"

    /** What goes, a line each; nothing is listed that there is none of. */
    fun goes(preview: DeletionPreview): List<String> = buildList {
        val goes = preview.goes
        add(SharedWords.deleteAccount(preview.email))
        add(SharedWords.deleteSessions(goes.sessions.toInt()))
        if (goes.devices > 0) add(SharedWords.deletePhones(goes.devices.toInt()))
        if (goes.apiKeys > 0) add(SharedWords.deleteApiKeys(goes.apiKeys.toInt()))
        if (goes.connectedApps > 0) add(SharedWords.deleteApps(goes.connectedApps.toInt()))
        preview.workspaces.filter { it.personalRows > 0 }.forEach { add(SharedWords.deleteRows(it.name)) }
    }

    fun stays(preview: DeletionPreview): String = SharedWords.deleteStayWords(shown(preview.deletedName))

    /** The server writes the name of a deleted account in English; any other name is left as it is. */
    private fun shown(name: String): String = if (name == SERVER_DELETED_NAME) SharedWords.deleteDeletedUser else name

    fun handover(workspace: WorkspaceFate): String = SharedWords.deleteOnlyOwner(
        workspace.name,
        SharedWords.deleteOtherMembers(workspace.otherMembers.toInt())
    )

    fun lone(workspace: WorkspaceFate): String = SharedWords.deleteEverything(workspace.name)

    fun code(email: String): String = SharedWords.deleteCodeSent(email)

    fun refusal(reason: DeletionRefusal): String = when (reason) {
        DeletionRefusal.HandoverNeeded -> SharedWords.deleteNeedsOwner
        DeletionRefusal.PreviewChanged -> SharedWords.deleteChanged
        DeletionRefusal.WorkspaceDeletionUnsupported -> SharedWords.deleteRefused(SharedWords.deleteUnsupported)
        DeletionRefusal.InProgress -> SharedWords.deleteInProgress
    }

    /** Where the person makes someone else owner: the workspace's members in the browser. */
    fun membersAddress(server: String, workspace: WorkspaceFate): String =
        "$server/app/${workspace.slug}/settings/members"
}
