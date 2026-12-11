/** What both apps' frames around the screens decide the same way. */
package app.tavren.tracklet.shared

import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.Refusal
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message

/** Names one person's visit of one workspace: the screens start over when it changes. */
val SessionState.SignedIn.visit: String
    get() = "${account.id}/${workspace.id}"

/**
 * What a link asks to see, once the workspace it names is the one in front. Null when it was in
 * another one, which is switched to: the screens start over there, and find the link still waiting.
 */
suspend fun pageAskedBy(link: AppLink.Page, session: SessionRepository): Favorite? {
    val signedIn = session.state.value as? SessionState.SignedIn
    val other = signedIn?.workspaces?.firstOrNull { it.slug == link.workspace }
        ?.takeIf { it.id != signedIn.workspace.id }
    if (other != null) {
        try {
            session.switchTo(other.id)
            return null
        } catch (_: TrackletException) {
            // It cannot be had now: the page says so for itself.
        }
    }
    return when (link) {
        is AppLink.Issue -> Favorite(FavoriteKind.Issue, link.identifier, "")
        is AppLink.Project -> Favorite(FavoriteKind.Project, link.id, "")
    }
}

/** That the server would not take a change, which has then been undone on the phone. */
val Refusal.words: String
    get() {
        val what = when (val refused = change) {
            is Change.CreateIssue -> SharedWords.refusedCreateIssue
            is Change.AddComment -> SharedWords.refusedComment
            is Change.Attach -> SharedWords.refusedAttach(refused.filename)
            else -> SharedWords.refusedChange
        }
        return "$what. ${failure.message()}"
    }

/** Do what `shown` offers, such as undoing; every screen then stops saying it. */
suspend fun Announcements.carryOut(shown: Announcement) {
    answer(shown)
    shown.act()
}
