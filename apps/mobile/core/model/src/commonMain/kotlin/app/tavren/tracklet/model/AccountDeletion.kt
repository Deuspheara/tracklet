/** What deleting one's own account does, as the server says before it is done. */
package app.tavren.tracklet.model

/** What deleting the account does to one workspace. */
enum class Fate {
    /** The person leaves it; what they wrote stays under the deleted name. */
    Leave,

    /** They are its only owner and others are in it: someone else must be made owner first. */
    HandoverNeeded,

    /** They are its only member: it goes with the account, once ticked. */
    DeletedWithYou
}

data class WorkspaceFate(
    val id: String,
    val name: String,
    val slug: String,
    val fate: Fate,
    /** The other people in it; agents do not count. */
    val otherMembers: Long,
    /** Their own rows there that go: notifications, favorites, drafts, private views. */
    val personalRows: Int
)

/** What goes besides the workspaces' rows. */
data class Goes(val sessions: Long, val devices: Long, val apiKeys: Long, val connectedApps: Long)

/** The server's preview. It changes nothing. */
data class DeletionPreview(
    val email: String,
    val workspaces: List<WorkspaceFate>,
    val goes: Goes,
    /** The name what they wrote is shown under afterwards. */
    val deletedName: String,
    /** Whether a workspace can go with its only member yet. */
    val workspaceDeletionSupported: Boolean
) {
    val handovers: List<WorkspaceFate> get() = workspaces.filter { it.fate == Fate.HandoverNeeded }
    val lone: List<WorkspaceFate> get() = workspaces.filter { it.fate == Fate.DeletedWithYou }

    /** A lone workspace the server cannot delete yet keeps the account. */
    val loneUnsupported: Boolean get() = lone.isNotEmpty() && !workspaceDeletionSupported
}

/** Why the server would not delete the account now. */
enum class DeletionRefusal { HandoverNeeded, PreviewChanged, WorkspaceDeletionUnsupported, InProgress }

/** The answer to a deletion. Other failures are a [TrackletException], a wrong code among them. */
sealed interface DeletionAnswer {
    data object Deleted : DeletionAnswer

    /** Nothing was deleted and the code was not used up; `preview` is how things stand now. */
    data class Refused(val reason: DeletionRefusal, val preview: DeletionPreview) : DeletionAnswer
}
