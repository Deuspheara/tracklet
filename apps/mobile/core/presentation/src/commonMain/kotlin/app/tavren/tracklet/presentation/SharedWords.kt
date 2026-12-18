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

    val pageSubscription: String get() = spoken(
        "Subscription",
        "Abonnement"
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

    val deleteDeletedUser: String get() = spoken(
        "Deleted user",
        "Utilisateur supprimé"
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
        "These have no other members: everything in them and their files are deleted with your account, including what former members added there.",
        "Ils n’ont aucun autre membre : leur contenu et leurs fichiers sont supprimés avec votre compte, y compris ce que d’anciens membres y ont ajouté."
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

    val navInbox: String get() = spoken(
        "Inbox",
        "Boîte de réception"
    )

    val navMyIssues: String get() = spoken(
        "My issues",
        "Mes tickets"
    )

    val navFavorites: String get() = spoken(
        "Favorites",
        "Favoris"
    )

    val navPinned: String get() = spoken(
        "Pinned project",
        "Projet épinglé"
    )

    val navPinnedShort: String get() = spoken(
        "Pinned",
        "Épinglé"
    )

    val navProjects: String get() = spoken(
        "Projects",
        "Projets"
    )

    val navViews: String get() = spoken(
        "Views",
        "Vues"
    )

    val navTeams: String get() = spoken(
        "Teams",
        "Équipes"
    )

    val navCycles: String get() = spoken(
        "Cycles",
        "Cycles"
    )

    val navInitiatives: String get() = spoken(
        "Initiatives",
        "Initiatives"
    )

    val navDocuments: String get() = spoken(
        "Documents",
        "Documents"
    )

    val navAgent: String get() = spoken(
        "Agent",
        "Agent"
    )

    val navTriage: String get() = spoken(
        "Triage",
        "Triage"
    )

    val navArchive: String get() = spoken(
        "Archive",
        "Archives"
    )

    val navDrafts: String get() = spoken(
        "Drafts",
        "Brouillons"
    )

    val navImport: String get() = spoken(
        "Import issues",
        "Importer des tickets"
    )

    val navDashboards: String get() = spoken(
        "Dashboards",
        "Tableaux de bord"
    )

    val navTimeline: String get() = spoken(
        "Timeline",
        "Chronologie"
    )

    val navList: String get() = spoken(
        "List",
        "Liste"
    )

    val navSearch: String get() = spoken(
        "Search",
        "Rechercher"
    )

    val navIssues: String get() = spoken(
        "Issues",
        "Tickets"
    )

    val navNoIssueOpen: String get() = spoken(
        "No issue open",
        "Aucun ticket ouvert"
    )

    val navSidebarWidth: String get() = spoken(
        "Sidebar width",
        "Largeur de la barre latérale"
    )

    val navWorkspace: String get() = spoken(
        "Workspace",
        "Espace de travail"
    )

    val navYourTeams: String get() = spoken(
        "Your teams",
        "Vos équipes"
    )

    val navExpanded: String get() = spoken(
        "Expanded",
        "Déplié"
    )

    val navCollapsed: String get() = spoken(
        "Collapsed",
        "Replié"
    )

    val navSwitchWorkspace: String get() = spoken(
        "Switch workspace",
        "Changer d’espace de travail"
    )

    val navFold: String get() = spoken(
        "Fold",
        "Replier"
    )

    val navUnfold: String get() = spoken(
        "Unfold",
        "Déplier"
    )

    val navSelected: String get() = spoken(
        "Selected",
        "Sélectionné"
    )

    val navNewIssue: String get() = spoken(
        "New issue",
        "Nouveau ticket"
    )

    val navOpen: String get() = spoken(
        "Open",
        "Ouvrir"
    )

    val navWorkspaceAndSettings: String get() = spoken(
        "Workspace and settings",
        "Espace de travail et réglages"
    )

    val navSwitchView: String get() = spoken(
        "Switch view",
        "Changer de vue"
    )

    val navSettings: String get() = spoken(
        "Settings",
        "Réglages"
    )

    val navBack: String get() = spoken(
        "Back",
        "Retour"
    )

    val navFoldSidebar: String get() = spoken(
        "Fold the sidebar",
        "Replier la barre latérale"
    )

    val navOpenSidebar: String get() = spoken(
        "Open the sidebar",
        "Ouvrir la barre latérale"
    )

    val navSynced: String get() = spoken(
        "Synced",
        "Synchronisé"
    )

    val navNoNotification: String get() = spoken(
        "No notification chosen",
        "Aucune notification choisie"
    )

    val navNoIssue: String get() = spoken(
        "No issue chosen",
        "Aucun ticket choisi"
    )

    val navNothing: String get() = spoken(
        "Nothing chosen",
        "Rien de choisi"
    )

    val navNoProject: String get() = spoken(
        "No project chosen",
        "Aucun projet choisi"
    )

    val navClosePalette: String get() = spoken(
        "Close the palette",
        "Fermer la palette"
    )

    val navNoResults: String get() = spoken(
        "No results",
        "Aucun résultat"
    )

    val navCommandOrSearch: String get() = spoken(
        "Command or search",
        "Commande ou recherche"
    )

    val navTypeCommand: String get() = spoken(
        "Type a command or search…",
        "Saisissez une commande ou une recherche…"
    )

    val menuGo: String get() = spoken(
        "Go",
        "Aller"
    )

    val menuIssue: String get() = spoken(
        "Issue",
        "Ticket"
    )

    val menuPalette: String get() = spoken(
        "Command palette",
        "Menu de commandes"
    )

    val menuSettings: String get() = spoken(
        "Settings…",
        "Réglages…"
    )

    val menuStatus: String get() = spoken(
        "Status…",
        "Statut…"
    )

    val menuAssign: String get() = spoken(
        "Assign…",
        "Assigner…"
    )

    val menuPriority: String get() = spoken(
        "Priority…",
        "Priorité…"
    )

    val menuLabels: String get() = spoken(
        "Labels…",
        "Étiquettes…"
    )

    val menuDue: String get() = spoken(
        "Set due date…",
        "Définir l’échéance…"
    )

    val menuEstimate: String get() = spoken(
        "Set estimate…",
        "Définir l’estimation…"
    )

    val menuSelectAll: String get() = spoken(
        "Select all issues",
        "Sélectionner tous les tickets"
    )

    val menuGoTriage: String get() = spoken(
        "Go to Triage",
        "Aller au triage"
    )

    val menuGoArchive: String get() = spoken(
        "Go to Archive",
        "Aller aux archives"
    )

    val menuHideSidebar: String get() = spoken(
        "Hide the sidebar",
        "Masquer la barre latérale"
    )

    val menuShowSidebar: String get() = spoken(
        "Show the sidebar",
        "Afficher la barre latérale"
    )

    val groupGoTo: String get() = spoken(
        "Go to",
        "Aller à"
    )

    val groupGeneral: String get() = spoken(
        "General",
        "Général"
    )

    val groupProject: String get() = spoken(
        "Project",
        "Projet"
    )

    val groupView: String get() = spoken(
        "View",
        "Vue"
    )

    val groupTeam: String get() = spoken(
        "Team",
        "Équipe"
    )

    val groupAnywhere: String get() = spoken(
        "Anywhere",
        "Partout"
    )

    val groupLists: String get() = spoken(
        "Lists",
        "Listes"
    )

    val groupListIssues: String get() = spoken(
        "Issues in a list",
        "Tickets d’une liste"
    )

    val groupBoard: String get() = spoken(
        "Board",
        "Tableau"
    )

    val commandOpenPalette: String get() = spoken(
        "Open command palette",
        "Ouvrir le menu de commandes"
    )

    val commandOpenSettings: String get() = spoken(
        "Settings",
        "Réglages"
    )

    val commandOpenHelp: String get() = spoken(
        "Keyboard shortcuts",
        "Raccourcis clavier"
    )

    val commandGoBack: String get() = spoken(
        "Go back",
        "Revenir en arrière"
    )

    val commandGoForward: String get() = spoken(
        "Go forward",
        "Avancer"
    )

    val commandCopyLink: String get() = spoken(
        "Copy link",
        "Copier le lien"
    )

    val commandCopyGitBranch: String get() = spoken(
        "Copy git branch name",
        "Copier le nom de branche git"
    )

    val commandToggleSidebar: String get() = spoken(
        "Show or hide the sidebar",
        "Afficher ou masquer la barre latérale"
    )

    val commandToggleListBoard: String get() = spoken(
        "Switch between list and board",
        "Basculer entre liste et tableau"
    )

    val commandToggleInsights: String get() = spoken(
        "Show or hide insights",
        "Afficher ou masquer les statistiques"
    )

    val commandColumnLeft: String get() = spoken(
        "Card in the column to the left",
        "Carte de la colonne de gauche"
    )

    val commandColumnRight: String get() = spoken(
        "Card in the column to the right",
        "Carte de la colonne de droite"
    )

    val commandMoveCardUp: String get() = spoken(
        "Move the card up",
        "Monter la carte"
    )

    val commandMoveCardDown: String get() = spoken(
        "Move the card down",
        "Descendre la carte"
    )

    val commandMoveCardLeft: String get() = spoken(
        "Move the card to the left",
        "Déplacer la carte à gauche"
    )

    val commandMoveCardRight: String get() = spoken(
        "Move the card to the right",
        "Déplacer la carte à droite"
    )

    val commandCreateIssue: String get() = spoken(
        "New issue",
        "Nouveau ticket"
    )

    val commandOpenSearch: String get() = spoken(
        "Search",
        "Rechercher"
    )

    val commandGoInbox: String get() = spoken(
        "Go to Inbox",
        "Aller à la boîte de réception"
    )

    val commandGoMyIssues: String get() = spoken(
        "Go to My issues",
        "Aller à Mes tickets"
    )

    val commandGoTeam: String get() = spoken(
        "Go to the team's issues",
        "Aller aux tickets de l’équipe"
    )

    val commandGoProjects: String get() = spoken(
        "Go to Projects",
        "Aller aux projets"
    )

    val commandGoViews: String get() = spoken(
        "Go to Views",
        "Aller aux vues"
    )

    val commandGoCycles: String get() = spoken(
        "Go to Cycles",
        "Aller aux cycles"
    )

    val commandGoInitiatives: String get() = spoken(
        "Go to Initiatives",
        "Aller aux initiatives"
    )

    val commandSelectNext: String get() = spoken(
        "Next issue",
        "Ticket suivant"
    )

    val commandSelectPrevious: String get() = spoken(
        "Previous issue",
        "Ticket précédent"
    )

    val commandToggleSelect: String get() = spoken(
        "Select or unselect",
        "Sélectionner ou désélectionner"
    )

    val commandExtendUp: String get() = spoken(
        "Extend the selection up",
        "Étendre la sélection vers le haut"
    )

    val commandExtendDown: String get() = spoken(
        "Extend the selection down",
        "Étendre la sélection vers le bas"
    )

    val commandSelectAll: String get() = spoken(
        "Select all",
        "Tout sélectionner"
    )

    val commandClearSelection: String get() = spoken(
        "Clear the selection",
        "Vider la sélection"
    )

    val commandOpenIssue: String get() = spoken(
        "Open issue",
        "Ouvrir le ticket"
    )

    val commandCloseIssue: String get() = spoken(
        "Close issue",
        "Fermer le ticket"
    )

    val commandStatus: String get() = spoken(
        "Status",
        "Statut"
    )

    val commandAssign: String get() = spoken(
        "Assign",
        "Assigner"
    )

    val commandPriority: String get() = spoken(
        "Priority",
        "Priorité"
    )

    val commandLabels: String get() = spoken(
        "Labels",
        "Étiquettes"
    )

    val commandDue: String get() = spoken(
        "Set due date",
        "Définir l’échéance"
    )

    val commandEstimate: String get() = spoken(
        "Set estimate",
        "Définir l’estimation"
    )

    val commandAddRelation: String get() = spoken(
        "Add relation",
        "Ajouter une relation"
    )

    val commandAddSubIssue: String get() = spoken(
        "Add sub-issue",
        "Ajouter un sous-ticket"
    )

    val commandSubscribe: String get() = spoken(
        "Subscribe or unsubscribe",
        "S’abonner ou se désabonner"
    )

    val commandDuplicate: String get() = spoken(
        "Duplicate",
        "Dupliquer"
    )

    val commandCopyId: String get() = spoken(
        "Copy ID",
        "Copier l’identifiant"
    )

    val commandIssueMenu: String get() = spoken(
        "Issue actions",
        "Actions sur le ticket"
    )

    val commandArchive: String get() = spoken(
        "Archive",
        "Archiver"
    )

    val commandDelete: String get() = spoken(
        "Delete",
        "Supprimer"
    )

    val commandPeek: String get() = spoken(
        "Peek at the issue",
        "Aperçu du ticket"
    )

    val commandInboxRead: String get() = spoken(
        "Mark read or unread",
        "Marquer comme lu ou non lu"
    )

    val commandSnooze: String get() = spoken(
        "Snooze",
        "Reporter"
    )

    val keySpace: String get() = spoken(
        "Space",
        "Espace"
    )

    val keyEscape: String get() = spoken(
        "Esc",
        "Échap"
    )

    val refusedCreateIssue: String get() = spoken(
        "The new issue was not filed",
        "Le nouveau ticket n’a pas été créé"
    )

    val refusedComment: String get() = spoken(
        "Your comment was not sent",
        "Votre commentaire n’a pas été envoyé"
    )

    val refusedChange: String get() = spoken(
        "A change was not saved",
        "Une modification n’a pas été enregistrée"
    )

    fun refusedAttach(name: Any): String = spoken(
        "$name was not attached",
        "$name n’a pas été joint"
    )

    val refusedNotYours: String get() = spoken(
        "Only the person who created this, or an admin, can delete it.",
        "Seule la personne qui l’a créé, ou un administrateur, peut le supprimer."
    )

    val refusedOtherTeam: String get() = spoken(
        "A team you are not in uses this. Ask someone in that team, or join it first.",
        "Une équipe dont vous ne faites pas partie s’en sert. Demandez à un de ses membres, ou rejoignez-la d’abord."
    )

    val refusedNameLength: String get() = spoken(
        "The name must be 1 to 120 characters.",
        "Le nom doit compter entre 1 et 120 caractères."
    )

    val refusedTextLength: String get() = spoken(
        "This text is too long.",
        "Ce texte est trop long."
    )

    val refusedCommentLength: String get() = spoken(
        "The comment is empty or too long.",
        "Le commentaire est vide ou trop long."
    )

    val refusedTitleNeeded: String get() = spoken(
        "An issue needs a title.",
        "Un ticket doit avoir un titre."
    )

    val refusedKeyUsed: String get() = spoken(
        "That key is already used.",
        "Cette clé est déjà utilisée."
    )

    val refusedKeyForm: String get() = spoken(
        "A team key is 2 to 6 letters or digits.",
        "La clé d’une équipe compte 2 à 6 lettres ou chiffres."
    )

    val refusedTeamName: String get() = spoken(
        "A team needs a name.",
        "Une équipe doit avoir un nom."
    )

    val refusedEmail: String get() = spoken(
        "This email address is not valid.",
        "Cette adresse e-mail n’est pas valide."
    )

    val refusedAddress: String get() = spoken(
        "This name or address is not valid.",
        "Ce nom ou cette adresse n’est pas valide."
    )

    val refusedAddressUsed: String get() = spoken(
        "This address is already taken.",
        "Cette adresse est déjà prise."
    )

    val refusedInvitation: String get() = spoken(
        "This invitation is invalid or has expired.",
        "Cette invitation n’est pas valide ou a expiré."
    )

    val refusedAgentName: String get() = spoken(
        "An agent’s name is 1 to 60 characters.",
        "Le nom d’un agent compte 1 à 60 caractères."
    )

    val refusedAdminOnly: String get() = spoken(
        "Only an admin can do this.",
        "Seul un administrateur peut faire cela."
    )

    val refusedOtherTeamWrite: String get() = spoken(
        "You cannot change the work of a team you are not in.",
        "Vous ne pouvez pas modifier le travail d’une équipe dont vous ne faites pas partie."
    )

    val refusedRelated: String get() = spoken(
        "These issues are already related.",
        "Ces tickets sont déjà liés."
    )

    val refusedSelfRelated: String get() = spoken(
        "An issue cannot be related to itself.",
        "Un ticket ne peut pas être lié à lui-même."
    )

    val refusedOwnParent: String get() = spoken(
        "An issue cannot be its own parent.",
        "Un ticket ne peut pas être son propre parent."
    )

    val refusedSubIssues: String get() = spoken(
        "At most 50 sub-issues at once.",
        "50 sous-tickets au maximum à la fois."
    )

    val refusedCycleStarted: String get() = spoken(
        "This cycle has already started.",
        "Ce cycle a déjà commencé."
    )

    val refusedAlreadyThere: String get() = spoken(
        "The issue is already in that team.",
        "Le ticket est déjà dans cette équipe."
    )

    val refusedOnlyMember: String get() = spoken(
        "A workspace where you are the only member cannot be deleted with your account yet.",
        "Un espace de travail dont vous êtes le seul membre ne peut pas encore être supprimé avec votre compte."
    )

    val refusedDeleting: String get() = spoken(
        "This account is already being deleted.",
        "Ce compte est déjà en cours de suppression."
    )

    val refusedSelfBlock: String get() = spoken(
        "You cannot block yourself.",
        "Vous ne pouvez pas vous bloquer vous-même."
    )

    val refusedAgentBlock: String get() = spoken(
        "Agents cannot be blocked.",
        "Les agents ne peuvent pas être bloqués."
    )

    val refusedOther: String get() = spoken(
        "The server refused this change.",
        "Le serveur a refusé cette modification."
    )

    fun navUnread(name: Any, count: Any): String = spoken(
        "$name, $count unread",
        "$name, non lus : $count"
    )

    fun navSwitchViewIn(name: Any): String = spoken(
        "Switch view, in $name",
        "Changer de vue, dans $name"
    )

    fun navNotOpened(name: Any): String = spoken(
        "$name could not be opened.",
        "Impossible d’ouvrir $name."
    )

    fun navSwitchWorkspaceIn(name: Any): String = spoken(
        "Switch workspace, in $name",
        "Changer d’espace de travail, dans $name"
    )

    fun navShortcut(keys: Any): String = spoken(
        "Shortcut $keys",
        "Raccourci $keys"
    )

    fun navActingOn(id: Any, title: Any): String = spoken(
        "Acting on $id, $title",
        "Sur $id, $title"
    )

    fun navToSend(count: Int): String = counted(
        count,
        one = listOf(
            "$count change to send",
            "$count modification à envoyer"
        ),
        other = listOf(
            "$count changes to send",
            "$count modifications à envoyer"
        )
    )

    val rowStatus: String get() = spoken(
        "Status",
        "Statut"
    )

    val rowAssign: String get() = spoken(
        "Assign",
        "Assigner"
    )

    val rowAssignToMe: String get() = spoken(
        "Assign to me",
        "Me l’assigner"
    )

    val rowPriority: String get() = spoken(
        "Priority",
        "Priorité"
    )

    val rowLabels: String get() = spoken(
        "Labels",
        "Étiquettes"
    )

    val rowDue: String get() = spoken(
        "Set due date",
        "Définir l’échéance"
    )

    val rowRecurring: String get() = spoken(
        "Make recurring",
        "Rendre récurrent"
    )

    val rowRemind: String get() = spoken(
        "Remind me",
        "Me le rappeler"
    )

    val rowEstimate: String get() = spoken(
        "Set estimate",
        "Définir l’estimation"
    )

    val rowProject: String get() = spoken(
        "Add to project",
        "Ajouter à un projet"
    )

    val rowCycle: String get() = spoken(
        "Cycle",
        "Cycle"
    )

    val rowRemoveParent: String get() = spoken(
        "Remove parent",
        "Retirer le parent"
    )

    val rowAddSubIssue: String get() = spoken(
        "Add sub-issue",
        "Ajouter un sous-ticket"
    )

    val rowAddRelation: String get() = spoken(
        "Add relation…",
        "Ajouter une relation…"
    )

    val rowUnsubscribe: String get() = spoken(
        "Unsubscribe",
        "Ne plus suivre"
    )

    val rowSubscribe: String get() = spoken(
        "Subscribe",
        "Suivre"
    )

    val rowDuplicate: String get() = spoken(
        "Duplicate",
        "Dupliquer"
    )

    val rowUnfavorite: String get() = spoken(
        "Remove from favorites",
        "Retirer des favoris"
    )

    val rowFavorite: String get() = spoken(
        "Add to favorites",
        "Ajouter aux favoris"
    )

    val rowMoveToTeam: String get() = spoken(
        "Move to team…",
        "Déplacer vers une équipe…"
    )

    val rowCopy: String get() = spoken(
        "Copy",
        "Copier"
    )

    val rowOpen: String get() = spoken(
        "Open issue",
        "Ouvrir le ticket"
    )

    val rowUnarchive: String get() = spoken(
        "Unarchive",
        "Désarchiver"
    )

    val rowArchive: String get() = spoken(
        "Archive",
        "Archiver"
    )

    val rowExport: String get() = spoken(
        "Export as CSV…",
        "Exporter en CSV…"
    )

    val rowDelete: String get() = spoken(
        "Delete…",
        "Supprimer…"
    )

    val rowCopyId: String get() = spoken(
        "Copy ID",
        "Copier l’identifiant"
    )

    val rowCopyUrl: String get() = spoken(
        "Copy URL",
        "Copier l’URL"
    )

    val rowCopyBranch: String get() = spoken(
        "Copy git branch name",
        "Copier le nom de branche git"
    )

    val rowCopyTitle: String get() = spoken(
        "Copy title",
        "Copier le titre"
    )

    val rowActions: String get() = spoken(
        "Issue actions",
        "Actions du ticket"
    )

    val propertyStatus: String get() = spoken(
        "Status",
        "Statut"
    )

    val propertyPriority: String get() = spoken(
        "Priority",
        "Priorité"
    )

    val propertyAssignee: String get() = spoken(
        "Assignee",
        "Responsable"
    )

    val propertyAgent: String get() = spoken(
        "Agent",
        "Agent"
    )

    val propertyLabels: String get() = spoken(
        "Labels",
        "Étiquettes"
    )

    val propertyProject: String get() = spoken(
        "Project",
        "Projet"
    )

    val propertyCycle: String get() = spoken(
        "Cycle",
        "Cycle"
    )

    val propertyMilestone: String get() = spoken(
        "Milestone",
        "Jalon"
    )

    val propertyEstimate: String get() = spoken(
        "Estimate",
        "Estimation"
    )

    val propertyDue: String get() = spoken(
        "Due date",
        "Échéance"
    )

    val propertyNoAgent: String get() = spoken(
        "No agent",
        "Aucun agent"
    )

    val propertyNoAssignee: String get() = spoken(
        "No assignee",
        "Aucun responsable"
    )

    val propertyNoProject: String get() = spoken(
        "No project",
        "Aucun projet"
    )

    val propertyNoCycle: String get() = spoken(
        "No cycle",
        "Aucun cycle"
    )

    val propertyNoMilestone: String get() = spoken(
        "No milestone",
        "Aucun jalon"
    )

    val propertyNoEstimate: String get() = spoken(
        "No estimate",
        "Aucune estimation"
    )

    val propertyNoDueDate: String get() = spoken(
        "No due date",
        "Aucune échéance"
    )

    val propertyNoStatus: String get() = spoken(
        "No status",
        "Aucun statut"
    )

    val propertyPickDate: String get() = spoken(
        "Pick a date…",
        "Choisir une date…"
    )

    fun propertyChange(property: Any): String = spoken(
        "Change $property",
        "Modifier : $property"
    )

    fun propertyPriorityIs(priority: Any): String = spoken(
        "Priority: $priority",
        "Priorité : $priority"
    )

    fun propertySearch(property: Any): String = spoken(
        "$property…",
        "$property…"
    )

    val chooseAll: String get() = spoken(
        "All",
        "Tous"
    )

    val chooseNone: String get() = spoken(
        "None",
        "Aucun"
    )

    val choosePastWeek: String get() = spoken(
        "Past week",
        "Semaine passée"
    )

    val choosePastMonth: String get() = spoken(
        "Past month",
        "Mois passé"
    )

    val chooseLastUpdated: String get() = spoken(
        "Last updated",
        "Dernière mise à jour"
    )

    val chooseNewest: String get() = spoken(
        "Newest",
        "Plus récents"
    )

    val chooseTitle: String get() = spoken(
        "Title",
        "Titre"
    )

    val chooseManual: String get() = spoken(
        "Manual",
        "Manuel"
    )

    val chooseNoGrouping: String get() = spoken(
        "No grouping",
        "Aucun regroupement"
    )

    val chooseTeam: String get() = spoken(
        "Team",
        "Équipe"
    )

    val chooseInProgress: String get() = spoken(
        "In progress",
        "En cours"
    )

    val chooseTodo: String get() = spoken(
        "Todo",
        "À faire"
    )

    val chooseDone: String get() = spoken(
        "Done",
        "Terminé"
    )

    val chooseAssigned: String get() = spoken(
        "Assigned",
        "Assignés"
    )

    val chooseCreated: String get() = spoken(
        "Created",
        "Créés"
    )

    val chooseSubscribed: String get() = spoken(
        "Subscribed",
        "Suivis"
    )

    val chooseList: String get() = spoken(
        "List",
        "Liste"
    )

    val chooseBoard: String get() = spoken(
        "Board",
        "Tableau"
    )

    val listIssues: String get() = spoken(
        "Issues",
        "Tickets"
    )

    val listIssue: String get() = spoken(
        "Issue",
        "Ticket"
    )

    val listThisTeam: String get() = spoken(
        "This team",
        "Cette équipe"
    )

    fun listNoStatusIn(team: Any, status: Any): String = spoken(
        "$team has no $status status",
        "$team n’a pas de statut $status"
    )

    val listNoMove: String get() = spoken(
        "Cards cannot be moved between these columns",
        "Les cartes ne peuvent pas passer d’une de ces colonnes à l’autre"
    )

    val listShowInsights: String get() = spoken(
        "Show insights",
        "Afficher les statistiques"
    )

    val listHideInsights: String get() = spoken(
        "Hide insights",
        "Masquer les statistiques"
    )

    val listClear: String get() = spoken(
        "Clear",
        "Effacer"
    )

    val listGone: String get() = spoken(
        "This view is no longer here",
        "Cette vue n’existe plus"
    )

    val listLoading: String get() = spoken(
        "Loading issues…",
        "Chargement des tickets…"
    )

    val listNoMatch: String get() = spoken(
        "No issues match these filters",
        "Aucun ticket ne correspond à ces filtres"
    )

    val listEmpty: String get() = spoken(
        "No issues",
        "Aucun ticket"
    )

    val listRetry: String get() = spoken(
        "Try again",
        "Réessayer"
    )

    val listLoadingMore: String get() = spoken(
        "Loading more issues",
        "Chargement d’autres tickets"
    )

    val listFilter: String get() = spoken(
        "Filter",
        "Filtrer"
    )

    val listFilterOn: String get() = spoken(
        "Filter, on",
        "Filtre actif"
    )

    val listDisplay: String get() = spoken(
        "Display",
        "Affichage"
    )

    val listNewShort: String get() = spoken(
        "New",
        "Nouveau"
    )

    val listDisplayOptions: String get() = spoken(
        "Display options",
        "Options d’affichage"
    )

    val listRefresh: String get() = spoken(
        "Refresh",
        "Actualiser"
    )

    val listMoreOptions: String get() = spoken(
        "More options",
        "Plus d’options"
    )

    val listFavoriteView: String get() = spoken(
        "Favorite view",
        "Ajouter la vue aux favoris"
    )

    val listFavoriteTeam: String get() = spoken(
        "Favorite team",
        "Ajouter l’équipe aux favoris"
    )

    val listNotifications: String get() = spoken(
        "Notifications",
        "Notifications"
    )

    fun listNewIn(name: Any): String = spoken(
        "New issue in $name",
        "Nouveau ticket dans $name"
    )

    val listNotSent: String get() = spoken(
        "Not sent",
        "Non envoyé"
    )

    val listSearch: String get() = spoken(
        "Search…",
        "Rechercher…"
    )

    val boardNotAll: String get() = spoken(
        "Some issues are not loaded yet.",
        "Certains tickets ne sont pas encore chargés."
    )

    val boardLoading: String get() = spoken(
        "Loading…",
        "Chargement…"
    )

    val boardLoadMore: String get() = spoken(
        "Load more issues",
        "Charger plus de tickets"
    )

    val boardOpenColumn: String get() = spoken(
        "Open column",
        "Ouvrir la colonne"
    )

    val boardFoldColumn: String get() = spoken(
        "Fold column",
        "Replier la colonne"
    )

    val boardHideColumn: String get() = spoken(
        "Hide column",
        "Masquer la colonne"
    )

    fun boardShow(name: Any, count: Any): String = spoken(
        "Show $name, $count issues",
        "Afficher $name, tickets : $count"
    )

    fun boardFold(name: Any): String = spoken(
        "Fold $name",
        "Replier $name"
    )

    val boardWaiting: String get() = spoken(
        "Waiting to be sent",
        "En attente d’envoi"
    )

    val viewSaveAs: String get() = spoken(
        "Save as view…",
        "Enregistrer comme vue…"
    )

    val viewEditDots: String get() = spoken(
        "Edit view…",
        "Modifier la vue…"
    )

    val viewLayout: String get() = spoken(
        "Layout",
        "Disposition"
    )

    val viewGroupBy: String get() = spoken(
        "Group by",
        "Regrouper par"
    )

    val viewLanes: String get() = spoken(
        "Lanes",
        "Couloirs"
    )

    val viewOrderBy: String get() = spoken(
        "Order by",
        "Trier par"
    )

    val viewCompletedIssues: String get() = spoken(
        "Completed issues",
        "Tickets terminés"
    )

    val viewShowSub: String get() = spoken(
        "Show sub-issues",
        "Afficher les sous-tickets"
    )

    val viewReset: String get() = spoken(
        "Reset display",
        "Réinitialiser l’affichage"
    )

    val viewGrouping: String get() = spoken(
        "Grouping",
        "Regroupement"
    )

    val viewOrdering: String get() = spoken(
        "Ordering",
        "Tri"
    )

    val viewSubIssues: String get() = spoken(
        "Sub-issues",
        "Sous-tickets"
    )

    val viewFilters: String get() = spoken(
        "Filters",
        "Filtres"
    )

    val viewClearFilters: String get() = spoken(
        "Clear filters",
        "Effacer les filtres"
    )

    val viewFilterBy: String get() = spoken(
        "Filter by…",
        "Filtrer par…"
    )

    val viewAssignees: String get() = spoken(
        "Assignees…",
        "Responsables…"
    )

    val viewLabelsSearch: String get() = spoken(
        "Labels…",
        "Étiquettes…"
    )

    val viewProjectsSearch: String get() = spoken(
        "Projects…",
        "Projets…"
    )

    val viewSave: String get() = spoken(
        "Save as view",
        "Enregistrer comme vue"
    )

    val viewEdit: String get() = spoken(
        "Edit view",
        "Modifier la vue"
    )

    val viewName: String get() = spoken(
        "View name",
        "Nom de la vue"
    )

    val viewWho: String get() = spoken(
        "Who sees it",
        "Qui la voit"
    )

    val viewOnlyMe: String get() = spoken(
        "Only me",
        "Moi seulement"
    )

    val viewTheTeam: String get() = spoken(
        "The team",
        "L’équipe"
    )

    val viewEveryone: String get() = spoken(
        "Everyone in the workspace",
        "Tout l’espace de travail"
    )

    val viewDelete: String get() = spoken(
        "Delete",
        "Supprimer"
    )

    val viewCancel: String get() = spoken(
        "Cancel",
        "Annuler"
    )

    val viewKeep: String get() = spoken(
        "Save",
        "Enregistrer"
    )

    val viewClose: String get() = spoken(
        "Close",
        "Fermer"
    )

    val viewDate: String get() = spoken(
        "Date",
        "Date"
    )

    val viewSetDate: String get() = spoken(
        "Set date",
        "Définir la date"
    )

    val peekOpen: String get() = spoken(
        "Open",
        "Ouvrir"
    )

    val peekDue: String get() = spoken(
        "Due",
        "Échéance"
    )

    fun peekOfSub(done: Any, total: Any): String = spoken(
        "$done of $total",
        "$done sur $total"
    )

    val insightsTitle: String get() = spoken(
        "Insights",
        "Statistiques"
    )

    val insightsBreakdown: String get() = spoken(
        "Breakdown",
        "Répartition"
    )

    val insightsTrend: String get() = spoken(
        "Trend",
        "Évolution"
    )

    val insightsMeasure: String get() = spoken(
        "Measure",
        "Mesure"
    )

    val insightsSplitBy: String get() = spoken(
        "Split by",
        "Ventiler par"
    )

    val insightsSegmentBy: String get() = spoken(
        "Segment by",
        "Segmenter par"
    )

    val insightsIssueCount: String get() = spoken(
        "Issues",
        "Tickets"
    )

    val insightsEstimate: String get() = spoken(
        "Estimate",
        "Estimation"
    )

    val insightsLeadTime: String get() = spoken(
        "Lead time",
        "Délai total"
    )

    val insightsCycleTime: String get() = spoken(
        "Cycle time",
        "Temps de cycle"
    )

    val insightsPoints: String get() = spoken(
        "pts",
        "pts"
    )

    val insightsDays: String get() = spoken(
        "d",
        "j"
    )

    val insightsLoading: String get() = spoken(
        "Loading insights",
        "Chargement des statistiques"
    )

    val insightsNothing: String get() = spoken(
        "No issues to measure",
        "Aucun ticket à mesurer"
    )

    val insightsNoTrend: String get() = spoken(
        "Nothing was made or completed yet",
        "Rien n’a encore été créé ni terminé"
    )

    val insightsCreated: String get() = spoken(
        "Created",
        "Créés"
    )

    val insightsCompleted: String get() = spoken(
        "Completed",
        "Terminés"
    )

    fun insightsOneDay(period: Any, created: Any, completed: Any): String = spoken(
        "$period: $created created, $completed completed. The line starts with a second day.",
        "$period : créés $created, terminés $completed. La courbe commence au deuxième jour."
    )

    fun insightsOneWeek(period: Any, created: Any, completed: Any): String = spoken(
        "$period: $created created, $completed completed. The line starts with a second week.",
        "$period : créés $created, terminés $completed. La courbe commence à la deuxième semaine."
    )

    fun insightsOneMonth(period: Any, created: Any, completed: Any): String = spoken(
        "$period: $created created, $completed completed. The line starts with a second month.",
        "$period : créés $created, terminés $completed. La courbe commence au deuxième mois."
    )

    val insightsPerDay: String get() = spoken(
        "Issues created and completed per day",
        "Tickets créés et terminés par jour"
    )

    val insightsPerWeek: String get() = spoken(
        "Issues created and completed per week",
        "Tickets créés et terminés par semaine"
    )

    val insightsPerMonth: String get() = spoken(
        "Issues created and completed per month",
        "Tickets créés et terminés par mois"
    )

    val saidViewSaved: String get() = spoken(
        "View saved",
        "Vue enregistrée"
    )

    val saidViewNotSaved: String get() = spoken(
        "The view was not saved",
        "La vue n’a pas été enregistrée"
    )

    val saidViewDeleted: String get() = spoken(
        "View deleted",
        "Vue supprimée"
    )

    val saidViewNotDeleted: String get() = spoken(
        "The view was not deleted",
        "La vue n’a pas été supprimée"
    )

    val saidOwnAncestor: String get() = spoken(
        "An issue cannot be its own ancestor",
        "Un ticket ne peut pas être son propre ancêtre"
    )

    fun saidNotMoved(id: Any): String = spoken(
        "$id was not moved",
        "$id n’a pas été déplacé"
    )

    fun saidSubIssueOf(id: Any, parent: Any): String = spoken(
        "$id is now a sub-issue of $parent",
        "$id est maintenant un sous-ticket de $parent"
    )

    val saidCardNotMoved: String get() = spoken(
        "The card was not moved",
        "La carte n’a pas été déplacée"
    )

    fun saidMovedTo(id: Any, column: Any): String = spoken(
        "$id moved to $column",
        "$id déplacé vers $column"
    )

    val saidUndo: String get() = spoken(
        "Undo",
        "Annuler"
    )

    val saidCopied: String get() = spoken(
        "Copied",
        "Copié"
    )

    fun saidCopiedMany(count: Any): String = spoken(
        "$count copied",
        "Copiés : $count"
    )

    fun saidArchived(id: Any): String = spoken(
        "$id archived",
        "$id archivé"
    )

    fun saidDeleted(id: Any): String = spoken(
        "$id deleted",
        "$id supprimé"
    )

    fun saidArchivedMany(count: Any): String = spoken(
        "$count issues archived",
        "$count tickets archivés"
    )

    fun saidDeletedMany(count: Any): String = spoken(
        "$count issues deleted",
        "$count tickets supprimés"
    )

    val saidDuplicated: String get() = spoken(
        "Issue duplicated",
        "Ticket dupliqué"
    )

    fun saidSelectedHeader(count: Any): String = spoken(
        "$count issues selected",
        "$count tickets sélectionnés"
    )

    fun listSelected(count: Int): String = counted(
        count,
        one = listOf(
            "$count selected",
            "$count sélectionné"
        ),
        other = listOf(
            "$count selected",
            "$count sélectionnés"
        )
    )

    fun listFilteredBy(count: Int): String = counted(
        count,
        one = listOf(
            "Filtered by $count property",
            "Filtré sur $count propriété"
        ),
        other = listOf(
            "Filtered by $count properties",
            "Filtré sur $count propriétés"
        )
    )

    fun boardHidden(count: Int): String = counted(
        count,
        one = listOf(
            "Show $count hidden column",
            "Afficher $count colonne masquée"
        ),
        other = listOf(
            "Show $count hidden columns",
            "Afficher $count colonnes masquées"
        )
    )

    fun insightsIssues(count: Int): String = counted(
        count,
        one = listOf(
            "$count issue",
            "$count ticket"
        ),
        other = listOf(
            "$count issues",
            "$count tickets"
        )
    )

    fun propertyPoints(count: Int): String = counted(
        count,
        one = listOf(
            "$count point",
            "$count point"
        ),
        other = listOf(
            "$count points",
            "$count points"
        )
    )

    val viewNoLanes: String get() = spoken(
        "No lanes",
        "Aucun couloir"
    )

    fun boardOptions(name: Any): String = spoken(
        "$name options",
        "Options de $name"
    )

    val boardBack: String get() = spoken(
        "Back to the board",
        "Revenir au tableau"
    )

    val pageLoading: String get() = spoken(
        "Loading…",
        "Chargement…"
    )

    val pageUnavailable: String get() = spoken(
        "This issue is not available",
        "Ce ticket n’est pas disponible"
    )

    val pageLinkCopied: String get() = spoken(
        "Link copied",
        "Lien copié"
    )

    val pageCopyLink: String get() = spoken(
        "Copy link",
        "Copier le lien"
    )

    val pageFavorite: String get() = spoken(
        "Favorite",
        "Ajouter aux favoris"
    )

    val pageMoreOptions: String get() = spoken(
        "More options",
        "Plus d’options"
    )

    val pageEditDescription: String get() = spoken(
        "Edit description",
        "Modifier la description"
    )

    val pageAttach: String get() = spoken(
        "Attach file",
        "Joindre un fichier"
    )

    val pageAddRelation: String get() = spoken(
        "Add relation",
        "Ajouter une relation"
    )

    val pageRefresh: String get() = spoken(
        "Refresh",
        "Actualiser"
    )

    val pageDelete: String get() = spoken(
        "Delete",
        "Supprimer"
    )

    val pageProperties: String get() = spoken(
        "Properties",
        "Propriétés"
    )

    val pageActivity: String get() = spoken(
        "Activity",
        "Activité"
    )

    val pageDeleted: String get() = spoken(
        "This issue was deleted",
        "Ce ticket a été supprimé"
    )

    val pageRestore: String get() = spoken(
        "Restore",
        "Restaurer"
    )

    val pageAddDescription: String get() = spoken(
        "Add description…",
        "Ajouter une description…"
    )

    val pageNewNotSent: String get() = spoken(
        "New issue · not sent",
        "Nouveau ticket · non envoyé"
    )

    val pageSubIssueOf: String get() = spoken(
        "Sub-issue of",
        "Sous-ticket de"
    )

    val pageEditTitle: String get() = spoken(
        "Edit title",
        "Modifier le titre"
    )

    val pageTitle: String get() = spoken(
        "Issue title",
        "Titre du ticket"
    )

    val pageAssign: String get() = spoken(
        "Assign",
        "Assigner"
    )

    val pageNone: String get() = spoken(
        "none",
        "aucun"
    )

    val pageAddProperty: String get() = spoken(
        "Add property",
        "Ajouter une propriété"
    )

    val pageReaction: String get() = spoken(
        "Reaction",
        "Réaction"
    )

    val pageNewSubIssue: String get() = spoken(
        "New sub-issue",
        "Nouveau sous-ticket"
    )

    val pageTitleField: String get() = spoken(
        "Title",
        "Titre"
    )

    val pageCreateSubIssue: String get() = spoken(
        "Create sub-issue",
        "Créer le sous-ticket"
    )

    val pageSearchIssues: String get() = spoken(
        "Search issues…",
        "Rechercher des tickets…"
    )

    val pageRemoveRelation: String get() = spoken(
        "Remove relation",
        "Retirer la relation"
    )

    val pageYourComment: String get() = spoken(
        "Your comment",
        "Votre commentaire"
    )

    val pageEditComment: String get() = spoken(
        "Edit comment",
        "Modifier le commentaire"
    )

    val pageDeleteComment: String get() = spoken(
        "Delete comment",
        "Supprimer le commentaire"
    )

    val pageDeleteCommentAsk: String get() = spoken(
        "Delete this comment?",
        "Supprimer ce commentaire ?"
    )

    val pageCannotUndo: String get() = spoken(
        "This cannot be undone.",
        "Cette action est irréversible."
    )

    val pageDeleteForGood: String get() = spoken(
        "Delete for good",
        "Supprimer définitivement"
    )

    val pageKeepIt: String get() = spoken(
        "Keep it",
        "Le garder"
    )

    val pageRemoveReminder: String get() = spoken(
        "Remove reminder",
        "Supprimer le rappel"
    )

    val pageActions: String get() = spoken(
        "Actions",
        "Actions"
    )

    val pageSubIssues: String get() = spoken(
        "Sub-issues",
        "Sous-tickets"
    )

    val pageRelations: String get() = spoken(
        "Relations",
        "Relations"
    )

    val pageFiles: String get() = spoken(
        "Files and links",
        "Fichiers et liens"
    )

    val pageBranches: String get() = spoken(
        "Branches",
        "Branches"
    )

    val pageShowChange: String get() = spoken(
        "Show the change",
        "Voir la modification"
    )

    val pageShowsChange: String get() = spoken(
        "Shows the change",
        "Affiche la modification"
    )

    val pageReply: String get() = spoken(
        "Reply",
        "Répondre"
    )

    val pageComment: String get() = spoken(
        "Comment",
        "Commenter"
    )

    val pageAddReaction: String get() = spoken(
        "Add reaction",
        "Ajouter une réaction"
    )

    val pageCommentActions: String get() = spoken(
        "Comment actions",
        "Actions sur le commentaire"
    )

    val pageEditingComment: String get() = spoken(
        "Editing your comment",
        "Modification de votre commentaire"
    )

    val pageStopEditing: String get() = spoken(
        "Stop editing",
        "Arrêter la modification"
    )

    val pageStopReplying: String get() = spoken(
        "Stop replying",
        "Annuler la réponse"
    )

    val pageLeaveComment: String get() = spoken(
        "Leave a comment…",
        "Écrire un commentaire…"
    )

    val pageSendComment: String get() = spoken(
        "Send comment",
        "Envoyer le commentaire"
    )

    val pageAComment: String get() = spoken(
        "a comment",
        "un commentaire"
    )

    val pageReminderRemoved: String get() = spoken(
        "Reminder removed",
        "Rappel supprimé"
    )

    val pageNoFileOffline: String get() = spoken(
        "The file cannot be had without a connection",
        "Le fichier n’est pas disponible hors connexion"
    )

    val versionTitle: String get() = spoken(
        "Description",
        "Description"
    )

    val versionNothing: String get() = spoken(
        "Nothing changed.",
        "Aucun changement."
    )

    val versionFailed: String get() = spoken(
        "This version could not be loaded. Try again later.",
        "Impossible de charger cette version. Réessayez plus tard."
    )

    val versionLoading: String get() = spoken(
        "Loading…",
        "Chargement…"
    )

    val versionAdded: String get() = spoken(
        "Added",
        "Ajouté"
    )

    val versionRemoved: String get() = spoken(
        "Removed",
        "Supprimé"
    )

    val versionUnchanged: String get() = spoken(
        "Unchanged",
        "Inchangé"
    )

    val describeClose: String get() = spoken(
        "Close",
        "Fermer"
    )

    val describeSaving: String get() = spoken(
        "Saving…",
        "Enregistrement…"
    )

    val describeSave: String get() = spoken(
        "Save",
        "Enregistrer"
    )

    val describeKept: String get() = spoken(
        "What you had written is still here.",
        "Votre texte est toujours là."
    )

    val describeDiscard: String get() = spoken(
        "Discard",
        "Abandonner"
    )

    val describeOpening: String get() = spoken(
        "Opening",
        "Ouverture"
    )

    val describeConflict: String get() = spoken(
        "Someone else changed this description while you were writing.",
        "Quelqu’un d’autre a modifié cette description pendant que vous écriviez."
    )

    val describeKeepMine: String get() = spoken(
        "Keep mine",
        "Garder la mienne"
    )

    val describeTakeTheirs: String get() = spoken(
        "Take theirs",
        "Prendre l’autre version"
    )

    val describeHideTheirs: String get() = spoken(
        "Hide theirs",
        "Masquer l’autre version"
    )

    val describeSeeTheirs: String get() = spoken(
        "See theirs",
        "Voir l’autre version"
    )

    val relationBlocks: String get() = spoken(
        "Blocks",
        "Bloque"
    )

    val relationBlockedBy: String get() = spoken(
        "Blocked by",
        "Bloqué par"
    )

    val relationRelated: String get() = spoken(
        "Related",
        "Lié"
    )

    val relationDuplicateOf: String get() = spoken(
        "Duplicate of",
        "Doublon de"
    )

    val relationDuplicatedBy: String get() = spoken(
        "Duplicated by",
        "A pour doublon"
    )

    val emojiThumbsUp: String get() = spoken(
        "Thumbs up",
        "Pouce levé"
    )

    val emojiThumbsDown: String get() = spoken(
        "Thumbs down",
        "Pouce baissé"
    )

    val emojiHeart: String get() = spoken(
        "Heart",
        "Cœur"
    )

    val emojiCelebrate: String get() = spoken(
        "Celebrate",
        "Fête"
    )

    val emojiSmile: String get() = spoken(
        "Smile",
        "Sourire"
    )

    val emojiEyes: String get() = spoken(
        "Eyes",
        "Yeux"
    )

    val emojiRocket: String get() = spoken(
        "Rocket",
        "Fusée"
    )

    val emojiDone: String get() = spoken(
        "Done",
        "Fait"
    )

    val blockHeading: String get() = spoken(
        "Heading",
        "Titre"
    )

    val blockBullet: String get() = spoken(
        "Bulleted list",
        "Liste à puces"
    )

    val blockNumbered: String get() = spoken(
        "Numbered list",
        "Liste numérotée"
    )

    val blockTodo: String get() = spoken(
        "Checklist",
        "Liste à cocher"
    )

    val blockQuote: String get() = spoken(
        "Quote",
        "Citation"
    )

    val blockCode: String get() = spoken(
        "Code",
        "Code"
    )

    val whatStatus: String get() = spoken(
        "status",
        "le statut"
    )

    val whatProject: String get() = spoken(
        "project",
        "le projet"
    )

    val whatCycle: String get() = spoken(
        "cycle",
        "le cycle"
    )

    val whatParent: String get() = spoken(
        "parent",
        "le ticket parent"
    )

    val whatDueDate: String get() = spoken(
        "due date",
        "l’échéance"
    )

    val whatDelegate: String get() = spoken(
        "delegate",
        "le délégué"
    )

    val whatPriority: String get() = spoken(
        "priority",
        "la priorité"
    )

    val whatEstimate: String get() = spoken(
        "estimate",
        "l’estimation"
    )

    val whatMilestone: String get() = spoken(
        "milestone",
        "le jalon"
    )

    val feedRemovedAssignee: String get() = spoken(
        "removed the assignee",
        "a retiré l’assignation"
    )

    val feedSelfAssigned: String get() = spoken(
        "self-assigned the issue",
        "s’est assigné le ticket"
    )

    val feedRemovedLabels: String get() = spoken(
        "removed the labels",
        "a retiré les étiquettes"
    )

    fun pageSomeoneCreated(name: Any): String = spoken(
        "$name created the issue",
        "$name a créé le ticket"
    )

    fun pageReplyingTo(name: Any): String = spoken(
        "Replying to $name",
        "Réponse à $name"
    )

    fun pageField(property: Any, value: Any): String = spoken(
        "$property: $value",
        "$property : $value"
    )

    fun pageReminderSet(at: Any): String = spoken(
        "Reminder set: $at",
        "Rappel défini : $at"
    )

    fun pageChildNotSent(title: Any): String = spoken(
        "$title · not sent",
        "$title · non envoyé"
    )

    fun versionNumber(number: Any): String = spoken(
        "Version $number",
        "Version $number"
    )

    fun versionLine(number: Any): String = spoken(
        "Line $number",
        "Ligne $number"
    )

    fun describeNotSaved(why: Any): String = spoken(
        "Not saved. $why Your text is kept.",
        "Non enregistré. $why Votre texte est conservé."
    )

    fun fileBytes(size: Any): String = spoken(
        "$size B",
        "$size o"
    )

    fun fileKilobytes(size: Any): String = spoken(
        "$size KB",
        "$size Ko"
    )

    fun fileMegabytes(size: Any): String = spoken(
        "$size MB",
        "$size Mo"
    )

    fun fileGigabytes(size: Any): String = spoken(
        "$size GB",
        "$size Go"
    )

    val decimalPoint: String get() = spoken(
        ".",
        ","
    )

    fun datesStarts(date: Any): String = spoken(
        "Starts $date",
        "Début : $date"
    )

    fun datesTarget(date: Any): String = spoken(
        "Target $date",
        "Échéance : $date"
    )

    fun feedReachedDefault(link: Any): String = spoken(
        "saw $link reach the default branch",
        "a vu $link arriver sur la branche par défaut"
    )

    fun feedMerged(link: Any): String = spoken(
        "saw $link merged",
        "a constaté la fusion de $link"
    )

    fun feedClosed(link: Any): String = spoken(
        "saw $link closed",
        "a constaté la fermeture de $link"
    )

    fun feedReopened(link: Any): String = spoken(
        "saw $link reopened",
        "a constaté la réouverture de $link"
    )

    fun feedReady(link: Any): String = spoken(
        "saw $link marked ready for review",
        "a vu $link passer en relecture"
    )

    fun feedDraft(link: Any): String = spoken(
        "saw $link turned into a draft",
        "a vu $link repasser en brouillon"
    )

    fun feedLinked(link: Any): String = spoken(
        "linked $link",
        "a lié $link"
    )

    fun feedEdited(added: Any, removed: Any): String = spoken(
        "edited the description · +$added −$removed",
        "a modifié la description · +$added −$removed"
    )

    fun feedMoved(from: Any, to: Any): String = spoken(
        "moved from $from to $to",
        "a déplacé de $from vers $to"
    )

    fun feedAssigned(to: Any): String = spoken(
        "assigned the issue to $to",
        "a assigné le ticket à $to"
    )

    fun feedRenamed(to: Any): String = spoken(
        "renamed the issue to “$to”",
        "a renommé le ticket en « $to »"
    )

    fun feedLabels(to: Any): String = spoken(
        "set the labels to $to",
        "a défini les étiquettes : $to"
    )

    fun feedRemoved(what: Any): String = spoken(
        "removed the $what",
        "a retiré $what"
    )

    fun feedChanged(what: Any, from: Any, to: Any): String = spoken(
        "changed $what from $from to $to",
        "a changé $what de $from à $to"
    )

    fun feedSet(what: Any, to: Any): String = spoken(
        "set $what to $to",
        "a défini $what : $to"
    )

    fun pageLabelCount(count: Int): String = counted(
        count,
        one = listOf(
            "$count label",
            "$count étiquette"
        ),
        other = listOf(
            "$count labels",
            "$count étiquettes"
        )
    )

    fun pageIdCopied(id: Any): String = spoken(
        "$id copied",
        "$id copié"
    )

    val triageNoTeam: String get() = spoken(
        "You are in no team",
        "Vous ne faites partie d’aucune équipe"
    )

    val triageOff: String get() = spoken(
        "Triage is off for this team",
        "Le triage est désactivé pour cette équipe"
    )

    val triageOffDetail: String get() = spoken(
        "A team's admin can turn it on in its settings.",
        "Un administrateur de l’équipe peut l’activer dans ses réglages."
    )

    val triageEmpty: String get() = spoken(
        "Nothing is waiting",
        "Rien n’est en attente"
    )

    val triageHide: String get() = spoken(
        "Hide those put off",
        "Masquer les tickets reportés"
    )

    val triageShow: String get() = spoken(
        "Show those put off",
        "Afficher les tickets reportés"
    )

    val triageAccept: String get() = spoken(
        "Accept",
        "Accepter"
    )

    val triageDecline: String get() = spoken(
        "Decline",
        "Refuser"
    )

    val triageSnooze: String get() = spoken(
        "Snooze",
        "Reporter"
    )

    val triageSnoozeDay: String get() = spoken(
        "Snooze a day",
        "Reporter d’un jour"
    )

    val triagePutOff: String get() = spoken(
        "Put off",
        "Reporté"
    )

    fun triagePutOffWith(priority: Any): String = spoken(
        "Put off · $priority",
        "Reporté · $priority"
    )

    val triageTomorrow: String get() = spoken(
        "Tomorrow",
        "Demain"
    )

    val triageThreeDays: String get() = spoken(
        "3 days",
        "3 jours"
    )

    val triageWeek: String get() = spoken(
        "A week",
        "Une semaine"
    )

    val triageMonth: String get() = spoken(
        "A month",
        "Un mois"
    )

    fun triageDecide(id: Any): String = spoken(
        "Decide about $id",
        "Décider du sort de $id"
    )

    val triageAccepted: String get() = spoken(
        "Accepted",
        "Accepté"
    )

    val triageDeclined: String get() = spoken(
        "Declined",
        "Refusé"
    )

    val triageSnoozed: String get() = spoken(
        "Snoozed",
        "Reporté"
    )

    val triageNeedsPriority: String get() = spoken(
        "Set a priority before it leaves triage",
        "Définissez une priorité avant de le sortir du triage"
    )

    val triageNotDecided: String get() = spoken(
        "It was not decided",
        "La décision n’a pas été enregistrée"
    )

    val archiveEmpty: String get() = spoken(
        "Nothing was put away",
        "Rien n’a été archivé"
    )

    val archiveIssues: String get() = spoken(
        "Archived issues",
        "Tickets archivés"
    )

    val archiveDeleted: String get() = spoken(
        "Deleted issues",
        "Tickets supprimés"
    )

    val archiveProjects: String get() = spoken(
        "Archived projects",
        "Projets archivés"
    )

    val archiveCycles: String get() = spoken(
        "Archived cycles",
        "Cycles archivés"
    )

    val archiveRestored: String get() = spoken(
        "Issue restored",
        "Ticket restauré"
    )

    val archiveNotRestored: String get() = spoken(
        "It was not restored",
        "La restauration a échoué"
    )

    fun archiveRestoreOne(id: Any): String = spoken(
        "Restore $id",
        "Restaurer $id"
    )

    val browseNewProject: String get() = spoken(
        "New project",
        "Nouveau projet"
    )

    val browseNewView: String get() = spoken(
        "New view",
        "Nouvelle vue"
    )

    val browseNew: String get() = spoken(
        "New",
        "Nouveau"
    )

    val browseDisplay: String get() = spoken(
        "Display",
        "Affichage"
    )

    val browseNoMatch: String get() = spoken(
        "No project matches",
        "Aucun projet ne correspond"
    )

    val browseNothing: String get() = spoken(
        "Nothing here",
        "Rien ici"
    )

    val browseName: String get() = spoken(
        "Name",
        "Nom"
    )

    val browseHealth: String get() = spoken(
        "Health",
        "Santé"
    )

    val browseLead: String get() = spoken(
        "Lead",
        "Responsable"
    )

    val browseTarget: String get() = spoken(
        "Target",
        "Échéance"
    )

    val browseProgress: String get() = spoken(
        "Progress",
        "Progression"
    )

    val browseAll: String get() = spoken(
        "All",
        "Tous"
    )

    val browseActive: String get() = spoken(
        "Active",
        "Actifs"
    )

    val browseDone: String get() = spoken(
        "Done",
        "Terminés"
    )

    val browsePersonal: String get() = spoken(
        "Personal",
        "Personnelles"
    )

    val browseShared: String get() = spoken(
        "Shared",
        "Partagées"
    )

    val browseFavoritesHere: String get() = spoken(
        "Your favorites will appear here.",
        "Vos favoris apparaîtront ici."
    )

    val browseNoFavorites: String get() = spoken(
        "No favorites",
        "Aucun favori"
    )

    val browseNoProjects: String get() = spoken(
        "No projects",
        "Aucun projet"
    )

    val browseNoViews: String get() = spoken(
        "No views",
        "Aucune vue"
    )

    val browseNoTeams: String get() = spoken(
        "No teams",
        "Aucune équipe"
    )

    val browseNoUpdate: String get() = spoken(
        "No update",
        "Aucun point d’étape"
    )

    val browseCreateProject: String get() = spoken(
        "Create project",
        "Créer le projet"
    )

    val browseSummary: String get() = spoken(
        "Summary",
        "Résumé"
    )

    val browseStart: String get() = spoken(
        "Start",
        "Début"
    )

    val browseCreateView: String get() = spoken(
        "Create view",
        "Créer la vue"
    )

    val browseVisibleTo: String get() = spoken(
        "Visible to",
        "Visible par"
    )

    val browseOnlyMine: String get() = spoken(
        "Personal",
        "Personnelle"
    )

    val browseProjectCreated: String get() = spoken(
        "Project created",
        "Projet créé"
    )

    val browseProjectNotCreated: String get() = spoken(
        "The project was not created",
        "Le projet n’a pas été créé"
    )

    val browseViewCreated: String get() = spoken(
        "View created",
        "Vue créée"
    )

    val browseViewNotCreated: String get() = spoken(
        "The view was not created",
        "La vue n’a pas été créée"
    )

    val browseDisplayOptions: String get() = spoken(
        "Display options",
        "Options d’affichage"
    )

    val browseLabel: String get() = spoken(
        "Label",
        "Étiquette"
    )

    val browseALabel: String get() = spoken(
        "A label",
        "Une étiquette"
    )

    val browseNoLabel: String get() = spoken(
        "No label",
        "Sans étiquette"
    )

    val browseDependency: String get() = spoken(
        "Dependency",
        "Dépendance"
    )

    val browseNoGrouping: String get() = spoken(
        "No grouping",
        "Aucun regroupement"
    )

    val browseTargetDate: String get() = spoken(
        "Target date",
        "Date cible"
    )

    val browseBlocked: String get() = spoken(
        "Blocked",
        "Bloqué"
    )

    val browseBlocking: String get() = spoken(
        "Blocking",
        "Bloquant"
    )

    val browseBrokenDependency: String get() = spoken(
        "Dependency broken",
        "Dépendance rompue"
    )

    val composeCreate: String get() = spoken(
        "Create issue",
        "Créer le ticket"
    )

    val composeDescription: String get() = spoken(
        "Description…",
        "Description…"
    )

    fun composeRemoveFile(name: Any): String = spoken(
        "Remove $name",
        "Retirer $name"
    )

    val composeDiscardDraft: String get() = spoken(
        "Discard draft",
        "Abandonner le brouillon"
    )

    val composeAttachShort: String get() = spoken(
        "Attach",
        "Joindre"
    )

    fun composeRemoveSubIssue(number: Any): String = spoken(
        "Remove sub-issue $number",
        "Retirer le sous-ticket $number"
    )

    val composeSubIssueTitle: String get() = spoken(
        "Sub-issue title",
        "Titre du sous-ticket"
    )

    val composeAddSubIssue: String get() = spoken(
        "Add sub-issue",
        "Ajouter un sous-ticket"
    )

    val composeNoTeam: String get() = spoken(
        "No team",
        "Aucune équipe"
    )

    val composeFiled: String get() = spoken(
        "Issue filed",
        "Ticket créé"
    )

    val composeView: String get() = spoken(
        "View",
        "Voir"
    )

    val draftsEmpty: String get() = spoken(
        "No drafts",
        "Aucun brouillon"
    )

    val draftsEmptyDetail: String get() = spoken(
        "An issue you start and leave unfiled is kept here until you finish it.",
        "Un ticket commencé et non créé est gardé ici jusqu’à ce que vous le terminiez."
    )

    val draftsResume: String get() = spoken(
        "Resume",
        "Reprendre"
    )

    val draftsUntitled: String get() = spoken(
        "Untitled draft",
        "Brouillon sans titre"
    )

    val attachTitle: String get() = spoken(
        "Attach",
        "Joindre"
    )

    val attachTakePhoto: String get() = spoken(
        "Take photo",
        "Prendre une photo"
    )

    val attachChoosePhoto: String get() = spoken(
        "Choose photo",
        "Choisir une photo"
    )

    val attachChooseFile: String get() = spoken(
        "Choose file",
        "Choisir un fichier"
    )

    val attachBadKind: String get() = spoken(
        "This kind of file cannot be attached.",
        "Ce type de fichier ne peut pas être joint."
    )

    val attachEmpty: String get() = spoken(
        "Empty files cannot be attached.",
        "Les fichiers vides ne peuvent pas être joints."
    )

    val attachTooBig: String get() = spoken(
        "Attachments are limited to 25 MB.",
        "Les pièces jointes sont limitées à 25 Mo."
    )

    val attachUnreadable: String get() = spoken(
        "This file could not be read.",
        "Impossible de lire ce fichier."
    )

    fun triageSnoozedCount(count: Int): String = counted(
        count,
        one = listOf(
            "$count put off",
            "$count reporté"
        ),
        other = listOf(
            "$count put off",
            "$count reportés"
        )
    )

    fun triageShowCount(count: Int): String = counted(
        count,
        one = listOf(
            "Show $count put off",
            "Afficher le ticket reporté"
        ),
        other = listOf(
            "Show $count put off",
            "Afficher les $count reportés"
        )
    )

    fun archiveKept(count: Int): String = counted(
        count,
        one = listOf(
            "Kept $count day",
            "Conservé $count jour"
        ),
        other = listOf(
            "Kept $count days",
            "Conservés $count jours"
        )
    )

    val browseLeadShort: String get() = spoken(
        "Lead",
        "Resp."
    )

    val navNoCycle: String get() = spoken(
        "No cycle chosen",
        "Aucun cycle choisi"
    )

    val cyclesCurrent: String get() = spoken(
        "Current",
        "En cours"
    )

    val cyclesUpcoming: String get() = spoken(
        "Upcoming",
        "À venir"
    )

    val cyclesPast: String get() = spoken(
        "Past",
        "Passés"
    )

    fun cyclesDay(day: Any, length: Any): String = spoken(
        "Day $day of $length",
        "Jour $day sur $length"
    )

    fun cyclesStartsIn(count: Int): String = counted(
        count,
        one = listOf(
            "Starts in $count day",
            "Commence dans $count jour"
        ),
        other = listOf(
            "Starts in $count days",
            "Commence dans $count jours"
        )
    )

    val cyclesEnded: String get() = spoken(
        "Ended",
        "Terminé"
    )

    val cyclesNone: String get() = spoken(
        "No cycles yet",
        "Aucun cycle pour l’instant"
    )

    val cyclesLoading: String get() = spoken(
        "Loading cycles…",
        "Chargement des cycles…"
    )

    val cyclesLoadingOne: String get() = spoken(
        "Loading…",
        "Chargement…"
    )

    val cyclesRetry: String get() = spoken(
        "Try again",
        "Réessayer"
    )

    val cyclesNotFound: String get() = spoken(
        "Cycle not found",
        "Cycle introuvable"
    )

    val cyclesMore: String get() = spoken(
        "More options",
        "Plus d’options"
    )

    val cyclesRefresh: String get() = spoken(
        "Refresh",
        "Actualiser"
    )

    val cyclesDisplay: String get() = spoken(
        "Display options",
        "Options d’affichage"
    )

    val cyclesFilter: String get() = spoken(
        "Filter",
        "Filtrer"
    )

    fun cyclesIssues(count: Int): String = counted(
        count,
        one = listOf(
            "$count issue",
            "$count ticket"
        ),
        other = listOf(
            "$count issues",
            "$count tickets"
        )
    )

    fun cyclesDoneCount(count: Int): String = counted(
        count,
        one = listOf(
            "$count done",
            "$count terminé"
        ),
        other = listOf(
            "$count done",
            "$count terminés"
        )
    )

    fun cyclesDoneOf(done: Any, total: Any): String = spoken(
        "$done of $total done",
        "Terminés : $done sur $total"
    )

    val cyclesEmpty: String get() = spoken(
        "Empty",
        "Vide"
    )

    val cyclesScope: String get() = spoken(
        "Scope",
        "Périmètre"
    )

    val cyclesStarted: String get() = spoken(
        "Started",
        "Commencés"
    )

    val cyclesDone: String get() = spoken(
        "Done",
        "Terminés"
    )

    val cyclesRemaining: String get() = spoken(
        "Remaining",
        "Restants"
    )

    fun cyclesPoints(count: Int): String = counted(
        count,
        one = listOf(
            "$count point",
            "$count point"
        ),
        other = listOf(
            "$count points",
            "$count points"
        )
    )

    fun cyclesOfScope(percent: Any): String = spoken(
        "$percent% of scope",
        "$percent % du périmètre"
    )

    fun cyclesDaysLeft(count: Int): String = counted(
        count,
        one = listOf(
            "$count day left",
            "$count jour restant"
        ),
        other = listOf(
            "$count days left",
            "$count jours restants"
        )
    )

    fun cyclesChart(name: Any): String = spoken(
        "Scope and finished issues of $name, day by day",
        "Périmètre et tickets terminés de $name, jour par jour"
    )

    val cyclesChartLoading: String get() = spoken(
        "Loading the chart",
        "Chargement du graphique"
    )

    val cyclesChartFailed: String get() = spoken(
        "The chart could not be loaded.",
        "Impossible de charger le graphique."
    )

    val cyclesNoIssues: String get() = spoken(
        "No issues in this cycle yet",
        "Aucun ticket dans ce cycle pour l’instant"
    )

    val initiativesNew: String get() = spoken(
        "New initiative",
        "Nouvelle initiative"
    )

    val initiativesCreate: String get() = spoken(
        "Create initiative",
        "Créer l’initiative"
    )

    val initiativesLoading: String get() = spoken(
        "Loading initiatives…",
        "Chargement des initiatives…"
    )

    val initiativesEmpty: String get() = spoken(
        "No initiatives yet",
        "Aucune initiative pour l’instant"
    )

    fun initiativesUnderRow(name: Any): String = spoken(
        "under $name",
        "fait partie de $name"
    )

    fun initiativesUnder(name: Any): String = spoken(
        "Under $name",
        "Fait partie de $name"
    )

    fun initiativesMark(status: Any): String = spoken(
        "Mark $status",
        "Marquer comme $status"
    )

    val initiativesSub: String get() = spoken(
        "Sub-initiatives",
        "Sous-initiatives"
    )

    val initiativesUpdates: String get() = spoken(
        "Updates",
        "Points d’étape"
    )

    val initiativesNoProjects: String get() = spoken(
        "No projects yet",
        "Aucun projet pour l’instant"
    )

    val initiativesOwner: String get() = spoken(
        "Owner",
        "Responsable"
    )

    val initiativesNoOwner: String get() = spoken(
        "No owner",
        "Aucun responsable"
    )

    val initiativesNotSet: String get() = spoken(
        "Not set",
        "Non définie"
    )

    fun initiativesDone(percent: Any): String = spoken(
        "$percent percent done",
        "Terminé à $percent %"
    )

    val initiativesCreated: String get() = spoken(
        "Initiative created",
        "Initiative créée"
    )

    val initiativesNotCreated: String get() = spoken(
        "The initiative was not created",
        "L’initiative n’a pas été créée"
    )

    val initiativesUpdateNotPosted: String get() = spoken(
        "The update was not posted",
        "Le point d’étape n’a pas été publié"
    )

    val initiativesArchived: String get() = spoken(
        "Initiative archived",
        "Initiative archivée"
    )

    val initiativesNotArchived: String get() = spoken(
        "The initiative was not archived",
        "L’initiative n’a pas été archivée"
    )

    val initiativesPlanned: String get() = spoken(
        "Planned",
        "Planifiée"
    )

    val initiativesActive: String get() = spoken(
        "Active",
        "Active"
    )

    val initiativesCompleted: String get() = spoken(
        "Completed",
        "Terminée"
    )

    val initiativesProposed: String get() = spoken(
        "Proposed",
        "Proposée"
    )

    val initiativesCanceled: String get() = spoken(
        "Canceled",
        "Annulée"
    )

    val documentsNew: String get() = spoken(
        "New document",
        "Nouveau document"
    )

    val documentsLoading: String get() = spoken(
        "Loading documents…",
        "Chargement des documents…"
    )

    val documentsEmpty: String get() = spoken(
        "No documents yet",
        "Aucun document pour l’instant"
    )

    val documentsEmptyDetail: String get() = spoken(
        "Write specs, notes and plans.",
        "Rédigez des spécifications, des notes et des plans."
    )

    val documentsUntitled: String get() = spoken(
        "Untitled",
        "Sans titre"
    )

    val documentsTemplate: String get() = spoken(
        "Template",
        "Modèle"
    )

    val documentsEdit: String get() = spoken(
        "Edit",
        "Modifier"
    )

    val documentsComments: String get() = spoken(
        "Comments",
        "Commentaires"
    )

    val documentsVersions: String get() = spoken(
        "Versions",
        "Versions"
    )

    fun documentsNotSaved(why: Any): String = spoken(
        "Not saved. $why",
        "Non enregistré. $why"
    )

    val documentsConflict: String get() = spoken(
        "Someone changed this text while you wrote. Saving replaces their change.",
        "Quelqu’un a modifié ce texte pendant que vous écriviez. L’enregistrement remplacera sa modification."
    )

    val documentsWrite: String get() = spoken(
        "Write…",
        "Écrivez…"
    )

    fun documentsVersionBy(author: Any, date: Any): String = spoken(
        "Version by $author, $date",
        "Version de $author, $date"
    )

    val documentsBackToNow: String get() = spoken(
        "Back to now",
        "Version actuelle"
    )

    val documentsNoVersions: String get() = spoken(
        "No versions yet",
        "Aucune version pour l’instant"
    )

    val documentsNoComments: String get() = spoken(
        "No comments yet",
        "Aucun commentaire pour l’instant"
    )

    val documentsChoosePassage: String get() = spoken(
        "Choose the passage",
        "Choisissez le passage"
    )

    val documentsCommentPlaceholder: String get() = spoken(
        "Comment",
        "Commentaire"
    )

    val documentsSend: String get() = spoken(
        "Send",
        "Envoyer"
    )

    val documentsReopen: String get() = spoken(
        "Reopen",
        "Rouvrir"
    )

    val documentsResolve: String get() = spoken(
        "Resolve",
        "Résoudre"
    )

    val documentsResolved: String get() = spoken(
        "Resolved",
        "Résolu"
    )

    val documentsListNotLoaded: String get() = spoken(
        "The list was not loaded",
        "La liste n’a pas été chargée"
    )

    val documentsCommentNotSent: String get() = spoken(
        "The comment was not sent",
        "Le commentaire n’a pas été envoyé"
    )

    val documentsThreadNotChanged: String get() = spoken(
        "The thread was not changed",
        "La discussion n’a pas été modifiée"
    )

    val documentsVersionNotRestored: String get() = spoken(
        "The version was not restored",
        "La version n’a pas été restaurée"
    )

    val documentsNotMade: String get() = spoken(
        "The document was not made",
        "Le document n’a pas été créé"
    )

    val documentsNotArchived: String get() = spoken(
        "The document was not archived",
        "Le document n’a pas été archivé"
    )

    val cyclesNew: String get() = spoken(
        "New cycle",
        "Nouveau cycle"
    )

    val cyclesEdit: String get() = spoken(
        "Edit cycle",
        "Modifier le cycle"
    )

    val cyclesCreate: String get() = spoken(
        "Create",
        "Créer"
    )

    val cyclesSave: String get() = spoken(
        "Save",
        "Enregistrer"
    )

    val cyclesCancel: String get() = spoken(
        "Cancel",
        "Annuler"
    )

    val cyclesName: String get() = spoken(
        "Name (optional)",
        "Nom (facultatif)"
    )

    val cyclesDescription: String get() = spoken(
        "Description (optional)",
        "Description (facultative)"
    )

    val cyclesTeam: String get() = spoken(
        "Team",
        "Équipe"
    )

    val cyclesStarts: String get() = spoken(
        "Starts",
        "Début"
    )

    val cyclesLength: String get() = spoken(
        "Duration",
        "Durée"
    )

    fun cyclesWeeks(count: Int): String = counted(
        count,
        one = listOf(
            "$count week",
            "$count semaine"
        ),
        other = listOf(
            "$count weeks",
            "$count semaines"
        )
    )

    fun cyclesEnds(day: Any): String = spoken(
        "Ends $day",
        "Fin : $day"
    )

    fun cyclesOverlaps(name: Any, from: Any, to: Any): String = spoken(
        "Overlaps $name ($from – $to)",
        "Chevauche $name ($from – $to)"
    )

    val cyclesStartNow: String get() = spoken(
        "Start now",
        "Démarrer maintenant"
    )

    val cyclesRollOver: String get() = spoken(
        "Roll over unfinished issues",
        "Reporter les tickets non terminés"
    )

    val cyclesCreated: String get() = spoken(
        "Cycle created",
        "Cycle créé"
    )

    val cyclesNotCreated: String get() = spoken(
        "The cycle was not created",
        "Le cycle n’a pas été créé"
    )

    val cyclesSaved: String get() = spoken(
        "Cycle saved",
        "Cycle enregistré"
    )

    val cyclesNotSaved: String get() = spoken(
        "The cycle was not saved",
        "Le cycle n’a pas été enregistré"
    )

    val cyclesStartedNow: String get() = spoken(
        "Cycle started",
        "Cycle démarré"
    )

    val cyclesNotStarted: String get() = spoken(
        "The cycle was not started",
        "Le cycle n’a pas été démarré"
    )

    val cyclesNotRolled: String get() = spoken(
        "Nothing was rolled over",
        "Rien n’a été reporté"
    )

    fun cyclesMoved(count: Int): String = counted(
        count,
        one = listOf(
            "$count issue moved",
            "$count ticket reporté"
        ),
        other = listOf(
            "$count issues moved",
            "$count tickets reportés"
        )
    )

    fun cyclesMovedTo(moved: Any, name: Any): String = spoken(
        "$moved to $name",
        "$moved vers $name"
    )

    val agentNewChat: String get() = spoken(
        "New chat",
        "Nouvelle discussion"
    )

    val agentChats: String get() = spoken(
        "Chats",
        "Discussions"
    )

    val agentNoChats: String get() = spoken(
        "No chats yet",
        "Aucune discussion pour l’instant"
    )

    val agentWorking: String get() = spoken(
        "Working…",
        "En cours…"
    )

    val agentAsk: String get() = spoken(
        "Ask the agent",
        "Demander à l’agent"
    )

    val agentAskHint: String get() = spoken(
        "It can look something up, or change issues and projects for you.",
        "Il peut chercher une information, ou modifier des tickets et des projets pour vous."
    )

    val agentAskLine: String get() = spoken(
        "Ask the agent to look something up, or to change issues and projects for you.",
        "Demandez à l’agent de chercher une information, ou de modifier des tickets et des projets pour vous."
    )

    val agentStopped: String get() = spoken(
        "Stopped",
        "Arrêté"
    )

    fun agentUsing(name: Any): String = spoken(
        "Using $name…",
        "Utilisation de $name…"
    )

    val agentPlaceholder: String get() = spoken(
        "Ask the agent…",
        "Demander à l’agent…"
    )

    val agentStop: String get() = spoken(
        "Stop",
        "Arrêter"
    )

    val agentSend: String get() = spoken(
        "Send",
        "Envoyer"
    )

    fun agentCredits(count: Int): String = counted(
        count,
        one = listOf(
            "$count AI credit left",
            "$count crédit IA restant"
        ),
        other = listOf(
            "$count AI credits left",
            "$count crédits IA restants"
        )
    )

    val agentWhyExternal: String get() = spoken(
        "It leaves Tracklet",
        "Cela sort de Tracklet"
    )

    val agentWhyDestructive: String get() = spoken(
        "It removes or closes things",
        "Cela supprime ou ferme des éléments"
    )

    val agentWhyEveryWrite: String get() = spoken(
        "Every change needs approval here",
        "Ici, chaque modification demande une approbation"
    )

    val agentWhyLimit: String get() = spoken(
        "It passes a write limit",
        "Cela dépasse une limite d’écriture"
    )

    val agentWhyChanged: String get() = spoken(
        "What it touches changed since it was asked",
        "L’élément visé a changé depuis la demande"
    )

    val agentWhyOther: String get() = spoken(
        "It needs approval",
        "Une approbation est nécessaire"
    )

    val agentStatusProposed: String get() = spoken(
        "Being checked",
        "Vérification en cours"
    )

    val agentStatusWaiting: String get() = spoken(
        "Waiting for approval",
        "En attente d’approbation"
    )

    val agentStatusAllowed: String get() = spoken(
        "Being done",
        "En cours d’exécution"
    )

    val agentStatusDone: String get() = spoken(
        "Done",
        "Terminé"
    )

    val agentStatusRefused: String get() = spoken(
        "Refused",
        "Refusé"
    )

    val agentStatusRejected: String get() = spoken(
        "Rejected",
        "Rejeté"
    )

    val agentStatusExpired: String get() = spoken(
        "Expired",
        "Expiré"
    )

    val agentStatusFailed: String get() = spoken(
        "Failed",
        "Échec"
    )

    val agentStatusQueued: String get() = spoken(
        "Queued",
        "En file d’attente"
    )

    val agentStatusRunning: String get() = spoken(
        "Running",
        "En cours"
    )

    val agentStatusCancelled: String get() = spoken(
        "Cancelled",
        "Annulé"
    )

    val agentStatusUndone: String get() = spoken(
        "Undone",
        "Annulé"
    )

    fun agentForPerson(name: Any): String = spoken(
        "for $name",
        "pour $name"
    )

    val agentApprove: String get() = spoken(
        "Approve",
        "Approuver"
    )

    fun agentApproveMore(count: Any): String = spoken(
        "Approve, and $count more like it",
        "Approuver, et jusqu’à $count du même type"
    )

    val agentReject: String get() = spoken(
        "Reject",
        "Rejeter"
    )

    val agentNoIssue: String get() = spoken(
        "No issue matches",
        "Aucun ticket ne correspond"
    )

    fun agentShownOf(shown: Any, total: Any): String = spoken(
        "$shown of $total",
        "$shown sur $total"
    )

    fun agentProjectProgress(done: Any, all: Any): String = spoken(
        "$done of $all",
        "$done sur $all"
    )

    val agentNotStopped: String get() = spoken(
        "The answer was not stopped",
        "La réponse n’a pas été arrêtée"
    )

    val agentChanged: String get() = spoken(
        "It changed since it was shown: look again.",
        "Cela a changé depuis l’affichage : vérifiez à nouveau."
    )

    val agentNotSent: String get() = spoken(
        "The question was not sent",
        "La question n’a pas été envoyée"
    )

    fun importReading(file: Any): String = spoken(
        "Reading $file…",
        "Lecture de $file…"
    )

    val importRunning: String get() = spoken(
        "Importing…",
        "Import en cours…"
    )

    val importNothing: String get() = spoken(
        "Nothing was read",
        "Rien n’a été lu"
    )

    val importFromCsv: String get() = spoken(
        "Import issues from a CSV file",
        "Importer des tickets depuis un fichier CSV"
    )

    val importFromCsvHint: String get() = spoken(
        "Each row of the file becomes an issue in the team you choose.",
        "Chaque ligne du fichier devient un ticket dans l’équipe choisie."
    )

    val importChooseFile: String get() = spoken(
        "Choose a file",
        "Choisir un fichier…"
    )

    fun importSummary(file: Any, rows: Any, ready: Any): String = spoken(
        "$file: $rows rows, $ready ready",
        "$file : lignes : $rows, prêtes : $ready"
    )

    val importColumns: String get() = spoken(
        "Columns",
        "Colonnes"
    )

    val importChooseTitleColumn: String get() = spoken(
        "Choose which column is the title.",
        "Choisissez la colonne qui contient le titre."
    )

    fun importNewLabels(names: Any): String = spoken(
        "New labels: $names",
        "Nouvelles étiquettes : $names"
    )

    val importFirstRows: String get() = spoken(
        "First rows",
        "Premières lignes"
    )

    fun importRowsWithProblem(count: Int): String = counted(
        count,
        one = listOf(
            "1 row has a problem",
            "$count ligne a un problème"
        ),
        other = listOf(
            "$count rows have a problem",
            "$count lignes ont un problème"
        )
    )

    fun importRowProblem(row: Any, message: Any): String = spoken(
        "Row $row: $message",
        "Ligne $row : $message"
    )

    fun importRun(count: Int): String = counted(
        count,
        one = listOf(
            "Import $count issues",
            "Importer $count ticket"
        ),
        other = listOf(
            "Import $count issues",
            "Importer $count tickets"
        )
    )

    val importSkip: String get() = spoken(
        "Skip",
        "Ignorer"
    )

    val importDescription: String get() = spoken(
        "Description",
        "Description"
    )

    fun importImported(count: Int): String = counted(
        count,
        one = listOf(
            "$count issues were imported",
            "$count ticket a été importé"
        ),
        other = listOf(
            "$count issues were imported",
            "$count tickets ont été importés"
        )
    )

    fun importDeletedAgain(count: Int): String = counted(
        count,
        one = listOf(
            "$count issues were deleted again",
            "$count ticket a de nouveau été supprimé"
        ),
        other = listOf(
            "$count issues were deleted again",
            "$count tickets ont de nouveau été supprimés"
        )
    )

    fun importLeftOut(count: Int): String = counted(
        count,
        one = listOf(
            "1 row was left out",
            "$count ligne a été laissée de côté"
        ),
        other = listOf(
            "$count rows were left out",
            "$count lignes ont été laissées de côté"
        )
    )

    val importAgain: String get() = spoken(
        "Import another file",
        "Importer un autre fichier"
    )

    fun importDeleted(count: Int): String = counted(
        count,
        one = listOf(
            "$count issues deleted",
            "$count ticket supprimé"
        ),
        other = listOf(
            "$count issues deleted",
            "$count tickets supprimés"
        )
    )

    val importNotDeleted: String get() = spoken(
        "They were not deleted",
        "Ils n’ont pas été supprimés"
    )

    val cyclesCreateCycle: String get() = spoken(
        "Create cycle",
        "Créer le cycle"
    )

    val cyclesAddIssues: String get() = spoken(
        "Add issues",
        "Ajouter des tickets"
    )

    val cyclesDates: String get() = spoken(
        "Dates",
        "Dates"
    )

    val cyclesWhen: String get() = spoken(
        "When",
        "Quand"
    )

    val cyclesIdeal: String get() = spoken(
        "Ideal pace",
        "Rythme idéal"
    )

    fun cyclesToday(day: Any): String = spoken(
        "Today $day",
        "Aujourd’hui $day"
    )

    val cyclesByWeek: String get() = spoken(
        "by week",
        "par semaine"
    )

    val cyclesByMonth: String get() = spoken(
        "by month",
        "par mois"
    )

    val cyclesAllPlanned: String get() = spoken(
        "Every issue of the team is in a cycle already",
        "Tous les tickets de l’équipe sont déjà dans un cycle"
    )

    val dashboardsRename: String get() = spoken(
        "Rename dashboard",
        "Renommer le tableau de bord"
    )

    val dashboardsNew: String get() = spoken(
        "New dashboard",
        "Nouveau tableau de bord"
    )

    val dashboardsRenameAction: String get() = spoken(
        "Rename",
        "Renommer"
    )

    val dashboardsMake: String get() = spoken(
        "Make dashboard",
        "Créer le tableau de bord"
    )

    val dashboardsLoading: String get() = spoken(
        "Loading dashboards…",
        "Chargement des tableaux de bord…"
    )

    val dashboardsNone: String get() = spoken(
        "No dashboards yet",
        "Aucun tableau de bord pour l’instant"
    )

    fun dashboardsCharts(count: Int): String = counted(
        count,
        one = listOf(
            "1 chart",
            "$count graphique"
        ),
        other = listOf(
            "$count charts",
            "$count graphiques"
        )
    )

    val dashboardsDelete: String get() = spoken(
        "Delete dashboard",
        "Supprimer le tableau de bord"
    )

    val dashboardsAddChart: String get() = spoken(
        "Add chart",
        "Ajouter un graphique"
    )

    val dashboardsNoCharts: String get() = spoken(
        "This dashboard has no charts",
        "Ce tableau de bord n’a aucun graphique"
    )

    fun dashboardsCannotDrawYet(count: Any): String = spoken(
        "Charts the apps cannot draw yet: $count",
        "Graphiques que les applications ne savent pas encore afficher : $count"
    )

    val dashboardsCannotDrawChart: String get() = spoken(
        "The apps cannot draw this chart yet",
        "Les applications ne savent pas encore afficher ce graphique"
    )

    fun dashboardsTitleBy(measure: Any, dimension: Any): String = spoken(
        "$measure by $dimension",
        "$measure par $dimension"
    )

    fun dashboardsOverTime(measure: Any): String = spoken(
        "$measure over time",
        "$measure : évolution"
    )

    val dashboardsAllIssues: String get() = spoken(
        "All issues",
        "Tous les tickets"
    )

    val dashboardsATeam: String get() = spoken(
        "A team",
        "Une équipe"
    )

    val dashboardsAProject: String get() = spoken(
        "A project",
        "Un projet"
    )

    val dashboardsAView: String get() = spoken(
        "A view",
        "Une vue"
    )

    val dashboardsNotMade: String get() = spoken(
        "The dashboard was not made",
        "Le tableau de bord n’a pas été créé"
    )

    val dashboardsNotRenamed: String get() = spoken(
        "The dashboard was not renamed",
        "Le tableau de bord n’a pas été renommé"
    )

    val dashboardsChartNotChanged: String get() = spoken(
        "The chart was not changed",
        "Le graphique n’a pas été modifié"
    )

    val dashboardsNotDeleted: String get() = spoken(
        "The dashboard was not deleted",
        "Le tableau de bord n’a pas été supprimé"
    )

    val dashboardsIssueCount: String get() = spoken(
        "Issue count",
        "Nombre de tickets"
    )

    val dashboardsEstimatePoints: String get() = spoken(
        "Estimate points",
        "Points d’estimation"
    )

    val dashboardsKind: String get() = spoken(
        "Kind",
        "Type"
    )

    val dashboardsKindColumns: String get() = spoken(
        "Columns",
        "Colonnes"
    )

    val dashboardsKindTrend: String get() = spoken(
        "Over time",
        "Évolution"
    )

    val dashboardsKindNumber: String get() = spoken(
        "Number",
        "Nombre"
    )

    val dashboardsChipScope: String get() = spoken(
        "Scope",
        "Périmètre"
    )

    fun dashboardsBy(name: Any): String = spoken(
        "By $name",
        "Par : $name"
    )

    val dashboardsByLabel: String get() = spoken(
        "By label",
        "Par étiquette"
    )

    val dashboardsNoSplit: String get() = spoken(
        "No split",
        "Sans répartition"
    )

    fun dashboardsSplitBy(name: Any): String = spoken(
        "Split: $name",
        "Répartition : $name"
    )

    val dashboardsSplit: String get() = spoken(
        "Split",
        "Répartition"
    )

    val dashboardsChartActions: String get() = spoken(
        "Chart actions",
        "Actions du graphique"
    )

    val dashboardsMoveEarlier: String get() = spoken(
        "Move earlier",
        "Déplacer avant"
    )

    val dashboardsMoveLater: String get() = spoken(
        "Move later",
        "Déplacer après"
    )

    val dashboardsRemoveChart: String get() = spoken(
        "Remove chart",
        "Retirer le graphique"
    )

    val timelineWeek: String get() = spoken(
        "Week",
        "Semaine"
    )

    val timelineMonth: String get() = spoken(
        "Month",
        "Mois"
    )

    val timelineQuarter: String get() = spoken(
        "Quarter",
        "Trimestre"
    )

    val timelineYear: String get() = spoken(
        "Year",
        "Année"
    )

    fun timelineMonths(count: Int): String = counted(
        count,
        one = listOf(
            "$count months",
            "$count mois"
        ),
        other = listOf(
            "$count months",
            "$count mois"
        )
    )

    fun timelineDays(count: Int): String = counted(
        count,
        one = listOf(
            "1 day",
            "$count jour"
        ),
        other = listOf(
            "$count days",
            "$count jours"
        )
    )

    val timelineNoDates: String get() = spoken(
        "No dates",
        "Sans dates"
    )

    val timelineLoading: String get() = spoken(
        "Loading projects…",
        "Chargement des projets…"
    )

    val timelineToday: String get() = spoken(
        "Today",
        "Aujourd’hui"
    )

    val timelineNotScheduled: String get() = spoken(
        "Not scheduled",
        "Non planifié"
    )

    fun timelineMilestone(name: Any): String = spoken(
        "Milestone $name",
        "Jalon $name"
    )

    fun timelineRange(name: Any, from: Any, to: Any): String = spoken(
        "$name, $from to $to",
        "$name : du $from au $to"
    )

    val timelineLength: String get() = spoken(
        "Length",
        "Durée"
    )

    val timelineNoIssues: String get() = spoken(
        "None",
        "Aucun"
    )

    fun timelineIssuesDone(done: Any, total: Any): String = spoken(
        "$done of $total done",
        "$done sur $total terminés"
    )

    val timelineSchedule: String get() = spoken(
        "Schedule from today",
        "Planifier à partir d’aujourd’hui"
    )

    val timelineOpenProject: String get() = spoken(
        "Open project",
        "Ouvrir le projet"
    )

    val timelineNotChanged: String get() = spoken(
        "The dates were not changed",
        "Les dates n’ont pas été modifiées"
    )

    fun boardColumnOptions(name: Any): String = spoken(
        "$name options",
        "Options de $name"
    )

    val controlClose: String get() = spoken(
        "Close",
        "Fermer"
    )

    val controlWorking: String get() = spoken(
        "Working",
        "En cours"
    )

    fun controlWorkingLabel(label: Any): String = spoken(
        "$label, working",
        "$label, en cours"
    )

    val controlSetDate: String get() = spoken(
        "Set date",
        "Définir la date"
    )

    val controlClear: String get() = spoken(
        "Clear",
        "Effacer"
    )

    fun controlFilterIs(field: Any, values: Any): String = spoken(
        "$field is $values",
        "$field : $values"
    )

    fun controlRemoveFilter(field: Any): String = spoken(
        "Remove the $field filter",
        "Retirer le filtre « $field »"
    )

    fun controlField(name: Any, value: Any): String = spoken(
        "$name: $value",
        "$name : $value"
    )

    fun controlColour(number: Any): String = spoken(
        "Colour $number",
        "Couleur $number"
    )

    val controlOpenLink: String get() = spoken(
        "Open link",
        "Ouvrir le lien"
    )

    val controlLoading: String get() = spoken(
        "Loading",
        "Chargement"
    )

    val controlRefreshing: String get() = spoken(
        "Refreshing",
        "Actualisation"
    )

    val controlCloseSection: String get() = spoken(
        "Close section",
        "Fermer la section"
    )

    val controlOpenSection: String get() = spoken(
        "Open section",
        "Ouvrir la section"
    )

    val controlOpened: String get() = spoken(
        "Open",
        "Ouvert"
    )

    val controlClosed: String get() = spoken(
        "Closed",
        "Fermé"
    )

    val controlPicture: String get() = spoken(
        "Picture",
        "Image"
    )

    val controlOpenPicture: String get() = spoken(
        "Open picture",
        "Ouvrir l’image"
    )

    val controlDone: String get() = spoken(
        "Done",
        "Fait"
    )

    val controlNotDone: String get() = spoken(
        "Not done",
        "Pas fait"
    )

    fun controlDiagram(name: Any): String = spoken(
        "Diagram: $name",
        "Schéma : $name"
    )

    val controlSignInCode: String get() = spoken(
        "Sign-in code",
        "Code de connexion"
    )

    val timelineNoLead: String get() = spoken(
        "No lead",
        "Sans responsable"
    )

    val lookCat: String get() = spoken(
        "Cat",
        "Chat"
    )

    val lookBlob: String get() = spoken(
        "Blob",
        "Goutte"
    )

    val lookPeach: String get() = spoken(
        "Peach",
        "Pêche"
    )

    val lookSprout: String get() = spoken(
        "Sprout",
        "Pousse"
    )

    val lookRobot: String get() = spoken(
        "Robot",
        "Robot"
    )

    val lookGhost: String get() = spoken(
        "Ghost",
        "Fantôme"
    )

    val lookWink: String get() = spoken(
        "Wink",
        "Clin d’œil"
    )

    val lookSmile: String get() = spoken(
        "Smile",
        "Sourire"
    )

    val lookHappy: String get() = spoken(
        "Happy",
        "Joyeux"
    )

    val lookOwl: String get() = spoken(
        "Owl eyes",
        "Yeux de hibou"
    )

    val lookVisor: String get() = spoken(
        "Visor",
        "Visière"
    )

    val lookWow: String get() = spoken(
        "Surprised",
        "Étonné"
    )

    val lookPhone: String get() = spoken(
        "Phone",
        "Téléphone"
    )

    val lookBug: String get() = spoken(
        "Bug",
        "Insecte"
    )

    val lookRocket: String get() = spoken(
        "Rocket",
        "Fusée"
    )

    val lookGlobe: String get() = spoken(
        "Globe",
        "Globe"
    )

    val lookPalette: String get() = spoken(
        "Palette",
        "Palette"
    )

    val lookServers: String get() = spoken(
        "Servers",
        "Serveurs"
    )

    val lookBulb: String get() = spoken(
        "Light bulb",
        "Ampoule"
    )

    val lookPicture: String get() = spoken(
        "Picture",
        "Image"
    )

    val lookLock: String get() = spoken(
        "Lock",
        "Cadenas"
    )

    val lookBubble: String get() = spoken(
        "Speech bubble",
        "Bulle de discussion"
    )

    val lookMegaphone: String get() = spoken(
        "Megaphone",
        "Porte-voix"
    )

    val lookStar: String get() = spoken(
        "Star",
        "Étoile"
    )

    val lookBlue: String get() = spoken(
        "Blue",
        "Bleu"
    )

    val lookIndigo: String get() = spoken(
        "Indigo",
        "Indigo"
    )

    val lookPurple: String get() = spoken(
        "Purple",
        "Violet"
    )

    val lookPink: String get() = spoken(
        "Pink",
        "Rose"
    )

    val lookOrange: String get() = spoken(
        "Orange",
        "Orange"
    )

    val lookYellow: String get() = spoken(
        "Yellow",
        "Jaune"
    )

    val lookGreen: String get() = spoken(
        "Green",
        "Vert"
    )

    val lookTurquoise: String get() = spoken(
        "Turquoise",
        "Turquoise"
    )

    val lookCyan: String get() = spoken(
        "Sky blue",
        "Bleu ciel"
    )
}
