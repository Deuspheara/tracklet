package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Failure

/** A failure as a sentence for the person using the app. */
fun Failure.message(): String = when (this) {
    Failure.Unreachable -> "Cannot reach the server."
    Failure.SignedOut -> "You have been signed out."
    Failure.NotFound -> "This is no longer available."
    is Failure.Refused -> reason.replaceFirstChar { it.uppercase() }
    is Failure.Conflict -> "Someone else changed this text meanwhile."
    Failure.Outdated -> "Update Tracklet to go on."
    Failure.Unexpected -> "Something went wrong."
}
