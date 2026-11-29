package app.tavren.tracklet.model

/** Why a request did not succeed, in terms a screen can act on. */
sealed interface Failure {
    /** The server could not be reached, or did not answer in time. */
    data object Unreachable : Failure

    /** The session is gone: sign in again. */
    data object SignedOut : Failure

    /** What was asked for is not there, or not for this person. */
    data object NotFound : Failure

    /** The server said no, in its words. */
    data class Refused(val reason: String) : Failure

    /** The text was changed by someone else since it was opened: `current` is how it reads now. */
    data class Conflict(val current: Description) : Failure

    /** The server no longer answers a version this old. */
    data object Outdated : Failure

    /** An answer this version cannot read, or an error of the server. */
    data object Unexpected : Failure
}

class TrackletException(val failure: Failure, cause: Throwable? = null) : Exception(failure.toString(), cause)
