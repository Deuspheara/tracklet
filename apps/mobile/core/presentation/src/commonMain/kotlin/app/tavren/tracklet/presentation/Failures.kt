package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.ATTACHMENT_REFUSED_EMPTY
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_SIZE
import app.tavren.tracklet.model.Failure

/** How the server words the two refusals of a removal. */
private const val NOT_YOURS = "only the person who created this, or an admin, can delete it"
private const val OTHER_TEAM = "this is used by a team you are not in"

/** `what` did not happen, followed by the server's reason when it gave one. */
fun Failure?.said(what: String): String = if (this is Failure.Refused) "$what. ${message()}" else what

/** A failure as a sentence for the person using the app. */
fun Failure.message(): String = when (this) {
    Failure.Unreachable -> SharedWords.failureUnreachable

    Failure.SignedOut -> SharedWords.failureSignedOut

    Failure.NotFound -> SharedWords.failureNotFound

    is Failure.Refused -> when (reason) {
        ATTACHMENT_REFUSED_KIND -> SharedWords.attachBadKind

        ATTACHMENT_REFUSED_EMPTY -> SharedWords.attachEmpty

        ATTACHMENT_REFUSED_SIZE -> SharedWords.attachTooBig

        else -> when {
            NOT_YOURS in reason -> SharedWords.refusedNotYours
            OTHER_TEAM in reason -> SharedWords.refusedOtherTeam
            else -> reason.replaceFirstChar { it.uppercase() }
        }
    }

    is Failure.Conflict -> SharedWords.failureConflict

    Failure.Outdated -> SharedWords.failureOutdated

    Failure.Unexpected -> SharedWords.failureUnexpected
}
