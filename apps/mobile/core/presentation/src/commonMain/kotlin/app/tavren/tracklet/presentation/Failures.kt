package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.ATTACHMENT_REFUSED_EMPTY
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_KIND
import app.tavren.tracklet.model.ATTACHMENT_REFUSED_SIZE
import app.tavren.tracklet.model.Failure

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

        else -> refusalWords(reason)
    }

    is Failure.Conflict -> SharedWords.failureConflict

    Failure.Outdated -> SharedWords.failureOutdated

    Failure.Unexpected -> SharedWords.failureUnexpected
}

/**
 * The refusals a person can meet, by the words of the server, which writes them in English only.
 * The first entry found in the reason wins.
 */
private val REFUSALS: List<Pair<String, () -> String>> = listOf(
    "only the person who created this, or an admin, can delete it" to { SharedWords.refusedNotYours },
    "this is used by a team you are not in" to { SharedWords.refusedOtherTeam },
    "cannot write into a group you do not belong to" to { SharedWords.refusedOtherTeamWrite },
    "name must be 1..=120 chars" to { SharedWords.refusedNameLength },
    "a comment must be 1" to { SharedWords.refusedCommentLength },
    "too long" to { SharedWords.refusedTextLength },
    "an issue needs a title" to { SharedWords.refusedTitleNeeded },
    "that key is already used" to { SharedWords.refusedKeyUsed },
    "a team with the key" to { SharedWords.refusedKeyUsed },
    "a team key is 2 to 6" to { SharedWords.refusedKeyForm },
    "a team needs a name" to { SharedWords.refusedTeamName },
    "invalid email or role" to { SharedWords.refusedEmail },
    "invalid email" to { SharedWords.refusedEmail },
    "invalid name or slug" to { SharedWords.refusedAddress },
    "slug already taken" to { SharedWords.refusedAddressUsed },
    "invalid or expired invitation" to { SharedWords.refusedInvitation },
    "an agent's name is 1 to 60 characters" to { SharedWords.refusedAgentName },
    "admins only" to { SharedWords.refusedAdminOnly },
    "admin only" to { SharedWords.refusedAdminOnly },
    "those issues are already related" to { SharedWords.refusedRelated },
    "an issue cannot be related to itself" to { SharedWords.refusedSelfRelated },
    "an issue cannot be its own ancestor" to { SharedWords.refusedOwnParent },
    "at most 50 sub-issues" to { SharedWords.refusedSubIssues },
    "this cycle has already started" to { SharedWords.refusedCycleStarted },
    "the issue is already in that team" to { SharedWords.refusedAlreadyThere },
    "a workspace you are the only member of" to { SharedWords.refusedOnlyMember },
    "this account is already being deleted" to { SharedWords.refusedDeleting },
    "you cannot block yourself" to { SharedWords.refusedSelfBlock },
    "agents cannot be blocked" to { SharedWords.refusedAgentBlock },
)

/** A refusal in the device's language. One not listed is the server's own words in English only. */
internal fun refusalWords(reason: String, english: Boolean = speaksEnglish()): String =
    REFUSALS.firstOrNull { it.first in reason }?.second?.invoke()
        ?: if (english) reason.replaceFirstChar { it.uppercase() } else SharedWords.refusedOther
