/** What the page that deletes the account says, the same on both phones. */
package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.model.DeletionRefusal
import app.tavren.tracklet.model.WorkspaceFate

object DeletionWords {
    const val INTRO = "Deleting your account cannot be undone."
    const val GOES = "What goes"
    const val STAYS = "What stays"
    const val HANDOVER = "Hand these over first"
    const val LONE = "Workspaces only you are in"
    const val CONFIRM = "Confirm"
    const val SEND_CODE = "Email me a code"
    const val SEND_AGAIN = "Send another code"
    const val CODE = "Code from the email"
    const val DELETE = "Delete my account"
    const val MEMBERS = "Open members in the browser"
    const val SUPPORT = "Ask support"
    const val TRY_AGAIN = "Try again"

    /** What goes, a line each; nothing is listed that there is none of. */
    fun goes(preview: DeletionPreview): List<String> = buildList {
        val goes = preview.goes
        add("Your account and its address, ${preview.email}")
        add(count(goes.sessions, "signed-in browser or app", "signed-in browsers and apps") + ", this one included")
        if (goes.devices > 0) add(count(goes.devices, "phone", "phones") + " registered for notifications")
        if (goes.apiKeys > 0) add(count(goes.apiKeys, "API key", "API keys"))
        if (goes.connectedApps > 0) add(count(goes.connectedApps, "connected app", "connected apps"))
        preview.workspaces.filter { it.personalRows > 0 }.forEach {
            add("Your notifications, favorites, drafts and private views in ${it.name}")
        }
    }

    fun stays(preview: DeletionPreview): String =
        "Issues, comments and documents you wrote stay in their workspaces, shown as " +
            "“${preview.deletedName}”, without your address. Names typed inside text stay as written."

    fun handover(workspace: WorkspaceFate): String = "You are the only owner of ${workspace.name}, which has " +
        count(workspace.otherMembers, "other member", "other members") +
        ". Make one of them owner, then come back here."

    fun lone(workspace: WorkspaceFate): String = "Delete ${workspace.name} and everything in it"

    const val LONE_UNSUPPORTED =
        "The app cannot delete a workspace together with your account yet, so your account stays for " +
            "now. Ask support to delete it, or invite someone, make them owner, and come back."

    const val LONE_NOTE = "These have no other members: they go with your account, with all their issues."

    fun code(email: String): String = "We emailed a code to $email. It works for 15 minutes."

    fun refusal(reason: DeletionRefusal): String = when (reason) {
        DeletionRefusal.HandoverNeeded -> "Nothing was deleted: a workspace still needs another owner."
        DeletionRefusal.PreviewChanged -> "Nothing was deleted: what would go has changed. Check it again."
        DeletionRefusal.WorkspaceDeletionUnsupported -> "Nothing was deleted. $LONE_UNSUPPORTED"
        DeletionRefusal.InProgress -> "This account is already being deleted."
    }

    /** Where the person makes someone else owner: the workspace's members in the browser. */
    fun membersAddress(server: String, workspace: WorkspaceFate): String =
        "$server/app/${workspace.slug}/settings/members"

    private fun count(n: Long, one: String, many: String) = if (n == 1L) "1 $one" else "$n $many"
}
