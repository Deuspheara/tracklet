package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.ATTACHMENT_REFUSED_EMPTY
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_SIZE
import app.tavren.tracklet.model.Failure

/** A failure as a sentence for the person using the app. */
fun Failure.message(): String = when (this) {
    Failure.Unreachable -> SharedWords.failureUnreachable

    Failure.SignedOut -> SharedWords.failureSignedOut

    Failure.NotFound -> SharedWords.failureNotFound

    is Failure.Refused -> when (reason) {
        ATTACHMENT_REFUSED_KIND -> SharedWords.attachBadKind
        ATTACHMENT_REFUSED_EMPTY -> SharedWords.attachEmpty
        ATTACHMENT_REFUSED_SIZE -> SharedWords.attachTooBig
        else -> reason.replaceFirstChar { it.uppercase() }
    }

    is Failure.Conflict -> SharedWords.failureConflict

    Failure.Outdated -> SharedWords.failureOutdated

    Failure.Unexpected -> SharedWords.failureUnexpected
}
