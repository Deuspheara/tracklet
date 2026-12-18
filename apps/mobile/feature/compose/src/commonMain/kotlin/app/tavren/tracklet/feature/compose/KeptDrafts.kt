package app.tavren.tracklet.feature.compose

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.Drafts
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.Mention
import app.tavren.tracklet.model.TrackletException
import kotlinx.serialization.Serializable

/** A file chosen for a new issue; what it holds is kept under `id`. */
@Serializable
data class DraftFile(val id: String, val name: String, val size: Long = 0)

/** A new issue as it is written down on the phone. */
@Serializable
data class KeptDraft(
    val teamId: String? = null,
    val issue: Issue,
    val description: String = "",
    val mentions: List<Mention> = emptyList(),
    val subIssues: List<String> = emptyList(),
    val files: List<DraftFile> = emptyList()
)

private const val NAME = "new-issue"

/** Where the draft of a new issue is kept, and what is said once it is filed. */
class KeptDrafts(
    private val drafts: Drafts,
    val announcements: Announcements,
    val links: LinkInbox,
    val shares: Shares
) {
    /** The draft left last time; none while the phone is nowhere to keep one. */
    suspend fun read(): KeptDraft? = try {
        drafts.read(NAME, KeptDraft.serializer())
    } catch (_: TrackletException) {
        null
    }

    /** Write the draft down, or with null forget it. */
    suspend fun write(draft: KeptDraft?) {
        try {
            drafts.keep(NAME, KeptDraft.serializer(), draft)
        } catch (_: TrackletException) {
            // The sheet still holds it; only a closed app would lose it.
        }
    }

    suspend fun keepFile(id: String, bytes: ByteArray) = drafts.keepFile(id, bytes)

    suspend fun file(id: String): ByteArray? = drafts.file(id)

    suspend fun dropFile(id: String) = drafts.dropFile(id)
}
