// Written by apps/web/scripts/i18n.ts from i18n/. Do not edit.
package app.tavren.tracklet.presentation

internal val LANGUAGES = listOf("en", "fr")

/** What the code both phone apps share says, in the device's language. */
// One entry a message: the table grows with the app.
@Suppress("TooManyFunctions", "LargeClass", "MaxLineLength")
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

    val pageSettings: String get() = spoken(
        "Settings",
        "Réglages"
    )

    val pageNotifications: String get() = spoken(
        "Notifications",
        "Notifications"
    )

    val pageAvatar: String get() = spoken(
        "Your avatar",
        "Votre avatar"
    )

    val pageDevices: String get() = spoken(
        "Signed-in devices",
        "Appareils connectés"
    )

    val pageBlocked: String get() = spoken(
        "Blocked people",
        "Personnes bloquées"
    )

    val pageLicences: String get() = spoken(
        "Licences",
        "Licences"
    )

    val pageLicence: String get() = spoken(
        "Licence",
        "Licence"
    )

    val pageDeleteAccount: String get() = spoken(
        "Delete account",
        "Supprimer le compte"
    )

    val logOutNow: String get() = spoken(
        "Log out",
        "Se déconnecter"
    )

    fun logOutUnsent(count: Int): String = counted(
        count,
        one = listOf(
            "Log out and lose $count unsent change",
            "Se déconnecter et perdre $count modification non envoyée"
        ),
        other = listOf(
            "Log out and lose $count unsent changes",
            "Se déconnecter et perdre $count modifications non envoyées"
        )
    )

    val crashSwitch: String get() = spoken(
        "Send crash reports",
        "Envoyer les rapports de plantage"
    )

    val crashNote: String get() = spoken(
        "When the app crashes, what went wrong goes to Tracklet's makers through Sentry, with email addresses, links, keys and quoted text taken out. It does not go to your server.",
        "Quand l’application plante, le détail de l’erreur est transmis aux créateurs de Tracklet via Sentry, sans les adresses e-mail, les liens, les clés ni les textes cités. Il n’est pas envoyé à votre serveur."
    )

    val slackSwitch: String get() = spoken(
        "Notifications in Slack",
        "Notifications dans Slack"
    )

    val slackUnlinked: String get() = spoken(
        "Link your Slack account on the web or in the desktop app to be told there too.",
        "Associez votre compte Slack sur le web ou dans l’application de bureau pour y être prévenu aussi."
    )

    fun slackLinkedAs(account: Any): String = spoken(
        "Linked as $account",
        "Associé : $account"
    )

    val slackLinked: String get() = spoken(
        "Linked",
        "Associé"
    )

    val offeredComment: String get() = spoken(
        "Comments",
        "Commentaires"
    )

    val offeredDocument: String get() = spoken(
        "Documents",
        "Documents"
    )

    val whenAssigned: String get() = spoken(
        "An issue is assigned to you.",
        "Un ticket vous est assigné."
    )

    val whenMentioned: String get() = spoken(
        "Someone writes @you.",
        "Quelqu’un vous mentionne avec @."
    )

    val whenStatus: String get() = spoken(
        "An issue you follow moves.",
        "Un ticket que vous suivez change de statut."
    )

    val whenComment: String get() = spoken(
        "Someone comments on an issue you follow.",
        "Quelqu’un commente un ticket que vous suivez."
    )

    val whenReminder: String get() = spoken(
        "A reminder you asked for.",
        "Un rappel que vous avez demandé."
    )

    val whenReaction: String get() = spoken(
        "Someone reacts to what you wrote.",
        "Quelqu’un réagit à ce que vous avez écrit."
    )

    val whenDocument: String get() = spoken(
        "A document you follow changes.",
        "Un document que vous suivez change."
    )

    val deleteIntro: String get() = spoken(
        "Deleting your account cannot be undone.",
        "La suppression de votre compte est définitive."
    )

    val deleteGoes: String get() = spoken(
        "What goes",
        "Ce qui est supprimé"
    )

    val deleteStays: String get() = spoken(
        "What stays",
        "Ce qui reste"
    )

    val deleteHandover: String get() = spoken(
        "Hand these over first",
        "À transmettre d’abord"
    )

    val deleteLone: String get() = spoken(
        "Workspaces only you are in",
        "Espaces de travail dont vous êtes le seul membre"
    )

    val deleteConfirm: String get() = spoken(
        "Confirm",
        "Confirmer"
    )

    val deleteSendCode: String get() = spoken(
        "Email me a code",
        "M’envoyer un code par e-mail"
    )

    val deleteSendAgain: String get() = spoken(
        "Send another code",
        "Envoyer un autre code"
    )

    val deleteCodeLabel: String get() = spoken(
        "Code from the email",
        "Code reçu par e-mail"
    )

    val deleteDelete: String get() = spoken(
        "Delete my account",
        "Supprimer mon compte"
    )

    val deleteMembers: String get() = spoken(
        "Open members in the browser",
        "Ouvrir les membres dans le navigateur"
    )

    val deleteSupport: String get() = spoken(
        "Ask support",
        "Contacter l’assistance"
    )

    fun deleteAccount(email: Any): String = spoken(
        "Your account and its address, $email",
        "Votre compte et son adresse, $email"
    )

    fun deleteSessions(count: Int): String = counted(
        count,
        one = listOf(
            "$count signed-in browser or app, this one included",
            "$count navigateur ou application connecté, celui-ci compris"
        ),
        other = listOf(
            "$count signed-in browsers and apps, this one included",
            "$count navigateurs et applications connectés, celui-ci compris"
        )
    )

    fun deletePhones(count: Int): String = counted(
        count,
        one = listOf(
            "$count phone registered for notifications",
            "$count téléphone inscrit aux notifications"
        ),
        other = listOf(
            "$count phones registered for notifications",
            "$count téléphones inscrits aux notifications"
        )
    )

    fun deleteApiKeys(count: Int): String = counted(
        count,
        one = listOf(
            "$count API key",
            "$count clé d’API"
        ),
        other = listOf(
            "$count API keys",
            "$count clés d’API"
        )
    )

    fun deleteApps(count: Int): String = counted(
        count,
        one = listOf(
            "$count connected app",
            "$count application connectée"
        ),
        other = listOf(
            "$count connected apps",
            "$count applications connectées"
        )
    )

    fun deleteRows(workspace: Any): String = spoken(
        "Your notifications, favorites, drafts and private views in $workspace",
        "Vos notifications, favoris, brouillons et vues privées dans $workspace"
    )

    fun deleteStayWords(name: Any): String = spoken(
        "Issues, comments and documents you wrote stay in their workspaces, shown as “$name”, without your address. Names typed inside text stay as written.",
        "Les tickets, commentaires et documents que vous avez écrits restent dans leurs espaces de travail, affichés au nom de « $name », sans votre adresse. Les noms saisis dans le texte restent tels quels."
    )

    fun deleteOnlyOwner(workspace: Any, members: Any): String = spoken(
        "You are the only owner of $workspace, which has $members. Make one of them owner, then come back here.",
        "Vous êtes le seul propriétaire de $workspace, qui compte $members. Nommez l’un d’eux propriétaire, puis revenez ici."
    )

    fun deleteOtherMembers(count: Int): String = counted(
        count,
        one = listOf(
            "$count other member",
            "$count autre membre"
        ),
        other = listOf(
            "$count other members",
            "$count autres membres"
        )
    )

    fun deleteEverything(workspace: Any): String = spoken(
        "Delete $workspace and everything in it",
        "Supprimer $workspace et tout son contenu"
    )

    val deleteUnsupported: String get() = spoken(
        "The app cannot delete a workspace together with your account yet, so your account stays for now. Ask support to delete it, or invite someone, make them owner, and come back.",
        "L’application ne peut pas encore supprimer un espace de travail en même temps que votre compte ; votre compte est donc conservé pour l’instant. Demandez à l’assistance de le supprimer, ou invitez quelqu’un, nommez cette personne propriétaire, puis revenez."
    )

    val deleteLoneNote: String get() = spoken(
        "These have no other members: they go with your account, with all their issues.",
        "Ils n’ont aucun autre membre : ils disparaissent avec votre compte, avec tous leurs tickets."
    )

    fun deleteCodeSent(email: Any): String = spoken(
        "We emailed a code to $email. It works for 15 minutes.",
        "Nous avons envoyé un code à $email. Il est valable 15 minutes."
    )

    val deleteNeedsOwner: String get() = spoken(
        "Nothing was deleted: a workspace still needs another owner.",
        "Rien n’a été supprimé : un espace de travail a encore besoin d’un autre propriétaire."
    )

    val deleteChanged: String get() = spoken(
        "Nothing was deleted: what would go has changed. Check it again.",
        "Rien n’a été supprimé : ce qui serait supprimé a changé. Vérifiez à nouveau."
    )

    fun deleteRefused(why: Any): String = spoken(
        "Nothing was deleted. $why",
        "Rien n’a été supprimé. $why"
    )

    val deleteInProgress: String get() = spoken(
        "This account is already being deleted.",
        "Ce compte est déjà en cours de suppression."
    )

    val statusBacklog: String get() = spoken(
        "Backlog",
        "Backlog"
    )

    val statusPlanned: String get() = spoken(
        "Planned",
        "Planifié"
    )

    val statusInProgress: String get() = spoken(
        "In Progress",
        "En cours"
    )

    val statusCompleted: String get() = spoken(
        "Completed",
        "Terminé"
    )

    val statusCanceled: String get() = spoken(
        "Canceled",
        "Annulé"
    )

    val healthOnTrack: String get() = spoken(
        "On track",
        "En bonne voie"
    )

    val healthAtRisk: String get() = spoken(
        "At risk",
        "À risque"
    )

    val healthOffTrack: String get() = spoken(
        "Off track",
        "En retard"
    )

    val priorityNone: String get() = spoken(
        "No priority",
        "Aucune priorité"
    )

    val priorityUrgent: String get() = spoken(
        "Urgent",
        "Urgente"
    )

    val priorityHigh: String get() = spoken(
        "High",
        "Élevée"
    )

    val priorityMedium: String get() = spoken(
        "Medium",
        "Moyenne"
    )

    val priorityLow: String get() = spoken(
        "Low",
        "Basse"
    )

    val projectSaidPosted: String get() = spoken(
        "Update posted",
        "Point d’étape publié"
    )

    val projectSaidStatusKept: String get() = spoken(
        "The status was not changed",
        "Le statut n’a pas été modifié"
    )

    val projectSaidLeadKept: String get() = spoken(
        "The lead was not changed",
        "Le responsable n’a pas été modifié"
    )

    val projectSaidDatesOrder: String get() = spoken(
        "The target date is before the start date",
        "La date cible précède la date de début"
    )

    val projectSaidDatesKept: String get() = spoken(
        "The dates were not changed",
        "Les dates n’ont pas été modifiées"
    )

    val projectSaidUnpinned: String get() = spoken(
        "Removed from the tab bar",
        "Retiré de la barre d’onglets"
    )

    val projectSaidPinned: String get() = spoken(
        "Pinned to the tab bar",
        "Épinglé à la barre d’onglets"
    )
}
