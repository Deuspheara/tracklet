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

    val timeJustNow: String get() = spoken(
        "just now",
        "à l’instant"
    )

    fun timeMinutesAgo(count: Any): String = spoken(
        "${count}min ago",
        "il y a $count min"
    )

    fun timeHoursAgo(count: Any): String = spoken(
        "${count}h ago",
        "il y a $count h"
    )

    fun timeDaysAgo(count: Any): String = spoken(
        "${count}d ago",
        "il y a $count j"
    )

    val timeMonths: String get() = spoken(
        "Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec",
        "janv.,févr.,mars,avr.,mai,juin,juil.,août,sept.,oct.,nov.,déc."
    )

    fun timeDay(month: Any, day: Any): String = spoken(
        "$month $day",
        "$day $month"
    )

    fun timeDayYear(month: Any, day: Any, year: Any): String = spoken(
        "$month $day, $year",
        "$day $month $year"
    )

    fun timeMoment(day: Any, clock: Any): String = spoken(
        "$day, $clock",
        "$day à $clock"
    )

    val choiceInAnHour: String get() = spoken(
        "In an hour",
        "Dans une heure"
    )

    val choiceToday: String get() = spoken(
        "Today",
        "Aujourd’hui"
    )

    val choiceTomorrow: String get() = spoken(
        "Tomorrow",
        "Demain"
    )

    val choiceTomorrowMorning: String get() = spoken(
        "Tomorrow morning",
        "Demain matin"
    )

    val choiceEndOfWeek: String get() = spoken(
        "End of this week",
        "Fin de semaine"
    )

    val choiceNextWeek: String get() = spoken(
        "Next week",
        "La semaine prochaine"
    )

    val choiceInTwoWeeks: String get() = spoken(
        "In two weeks",
        "Dans deux semaines"
    )

    val choiceInAMonth: String get() = spoken(
        "In a month",
        "Dans un mois"
    )

    val noticeSomeone: String get() = spoken(
        "Someone",
        "Quelqu’un"
    )

    fun noticeAssigned(who: Any): String = spoken(
        "$who assigned it to you",
        "$who vous l’a attribué"
    )

    fun noticeMentioned(who: Any): String = spoken(
        "$who mentioned you",
        "$who vous a mentionné"
    )

    fun noticeStatus(who: Any): String = spoken(
        "$who changed its status",
        "$who a changé son statut"
    )

    fun noticeComment(who: Any): String = spoken(
        "$who commented",
        "$who a commenté"
    )

    val noticeReminder: String get() = spoken(
        "You asked to be reminded",
        "Vous avez demandé un rappel"
    )

    fun noticeReaction(who: Any): String = spoken(
        "$who reacted",
        "$who a réagi"
    )

    fun noticeDocument(who: Any): String = spoken(
        "$who changed a document",
        "$who a modifié un document"
    )

    fun noticeUpdated(who: Any): String = spoken(
        "$who updated it",
        "$who l’a mis à jour"
    )

    val noticeDeleted: String get() = spoken(
        "Notification deleted",
        "Notification supprimée"
    )

    val noticeSnoozed: String get() = spoken(
        "Notification snoozed",
        "Notification reportée"
    )

    val noticeUndo: String get() = spoken(
        "Undo",
        "Annuler"
    )

    fun noticeHidden(count: Int): String = counted(
        count,
        one = listOf(
            "$count notification hidden by filters",
            "$count notification masquée par les filtres"
        ),
        other = listOf(
            "$count notifications hidden by filters",
            "$count notifications masquées par les filtres"
        )
    )

    val kindAssigned: String get() = spoken(
        "Assignments",
        "Attributions"
    )

    val kindMentioned: String get() = spoken(
        "Mentions",
        "Mentions"
    )

    val kindStatus: String get() = spoken(
        "Status changes",
        "Changements de statut"
    )

    val kindComment: String get() = spoken(
        "Comments and replies",
        "Commentaires et réponses"
    )

    val kindReminder: String get() = spoken(
        "Reminders",
        "Rappels"
    )

    val kindReaction: String get() = spoken(
        "Reactions",
        "Réactions"
    )

    val kindDocument: String get() = spoken(
        "Document changes",
        "Modifications de documents"
    )

    val kindOther: String get() = spoken(
        "Other",
        "Autres"
    )

    val foundAll: String get() = spoken(
        "All",
        "Tout"
    )

    val foundIssues: String get() = spoken(
        "Issues",
        "Tickets"
    )

    val foundProjects: String get() = spoken(
        "Projects",
        "Projets"
    )

    val foundViews: String get() = spoken(
        "Views",
        "Vues"
    )

    val foundTeams: String get() = spoken(
        "Teams",
        "Équipes"
    )

    val foundIssue: String get() = spoken(
        "Issue",
        "Ticket"
    )

    val foundProject: String get() = spoken(
        "Project",
        "Projet"
    )

    val foundView: String get() = spoken(
        "View",
        "Vue"
    )

    val foundTeam: String get() = spoken(
        "Team",
        "Équipe"
    )
}
