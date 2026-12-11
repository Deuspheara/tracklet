// Written by apps/web/scripts/i18n.ts from i18n/. Do not edit.
package app.tavren.tracklet.presentation

internal val LANGUAGES = listOf("en", "fr")

/** What the code both phone apps share says, in the device's language. */
object SharedWords {
    val failureUnreachable: String get() = spoken(
        "Cannot reach the server.",
        "Impossible de joindre le serveur."
    )

    val failureSignedOut: String get() = spoken(
        "You have been signed out.",
        "Vous avez été déconnecté."
    )

    val failureNotFound: String get() = spoken(
        "This is no longer available.",
        "Cet élément n’est plus disponible."
    )

    val failureConflict: String get() = spoken(
        "Someone else changed this text meanwhile.",
        "Quelqu’un d’autre a modifié ce texte entre-temps."
    )

    val failureOutdated: String get() = spoken(
        "Update Tracklet to go on.",
        "Mettez Tracklet à jour pour continuer."
    )

    val failureUnexpected: String get() = spoken(
        "Something went wrong.",
        "Une erreur s’est produite."
    )

    val failureOtherServer: String get() = spoken(
        "This link belongs to another server.",
        "Ce lien appartient à un autre serveur."
    )
}
