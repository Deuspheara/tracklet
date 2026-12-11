/**
 * The commands both apps can run from the keyboard, with the desktop app's keys. The registry is a
 * part of `crates/desktop/keymap.default.json`: the same key does the same thing in the same place,
 * and a test reads the desktop's file to keep it so. The apps bind it their own way (Compose key
 * events, SwiftUI shortcuts and menus) and show the keys from it.
 */
package app.tavren.tracklet.presentation.commands

import app.tavren.tracklet.presentation.SharedWords

/** What a key can ask for; `desktop` names the desktop's action. */
enum class Command(val desktop: String) {
    OpenPalette("tracklet::OpenPalette"),
    OpenSettings("settings::GoSettings"),
    OpenHelp("tracklet::OpenHelp"),
    GoBack("tracklet::GoBack"),
    GoForward("tracklet::GoForward"),
    CopyLink("tracklet::CopyLink"),
    CopyGitBranch("tracklet::CopyGitBranch"),
    ToggleSidebar("tracklet::ToggleSidebar"),
    ToggleListBoard("tracklet::ToggleListBoard"),
    ToggleInsights("insights::ToggleInsights"),
    ColumnLeft("board::ColumnLeft"),
    ColumnRight("board::ColumnRight"),
    MoveCardUp("board::MoveCardUp"),
    MoveCardDown("board::MoveCardDown"),
    MoveCardLeft("board::MoveCardLeft"),
    MoveCardRight("board::MoveCardRight"),

    CreateIssue("tracklet::CreateIssue"),
    OpenSearch("tracklet::OpenSearch"),
    GoInbox("tracklet::GoInbox"),
    GoMyIssues("tracklet::GoMyIssues"),
    GoTeam("tracklet::GoTeam"),
    GoProjects("tracklet::GoProjects"),
    GoViews("tracklet::GoViews"),
    GoCycles("tracklet::GoCycles"),
    GoInitiatives("tracklet::GoInitiatives"),

    SelectNext("tracklet::SelectNext"),
    SelectPrevious("tracklet::SelectPrev"),
    ToggleSelect("tracklet::ToggleSelect"),
    ExtendSelectionUp("list::ExtendSelectionUp"),
    ExtendSelectionDown("list::ExtendSelectionDown"),
    SelectAll("list::SelectAllIssues"),
    ClearSelection("tracklet::ClearSelection"),
    OpenIssue("tracklet::OpenIssue"),
    CloseIssue("tracklet::CloseDetail"),

    PickStatus("tracklet::PickStatus"),
    PickAssignee("tracklet::PickAssignee"),
    PickPriority("tracklet::PickPriority"),
    PickLabel("tracklet::PickLabel"),
    PickDue("issue::PickDue"),
    PickEstimate("issue::PickEstimate"),
    AddRelation("issue::AddRelation"),
    AddSubIssue("issue::AddSubIssue"),
    ToggleSubscribe("issue::ToggleSubscribe"),
    DuplicateIssue("issue::DuplicateIssue"),
    CopyIssueId("issue::CopyIssueId"),
    OpenIssueMenu("issue::OpenIssueMenu"),
    Archive("tracklet::ArchiveSelected"),
    DeleteIssue("issue::DeleteIssue"),
    TogglePeek("fx::TogglePeek"),

    InboxToggleUnread("tracklet::InboxToggleUnread"),
    InboxSnooze("tracklet::InboxSnooze");

    val title: String
        get() = when (this) {
            OpenPalette -> SharedWords.commandOpenPalette
            OpenSettings -> SharedWords.commandOpenSettings
            OpenHelp -> SharedWords.commandOpenHelp
            GoBack -> SharedWords.commandGoBack
            GoForward -> SharedWords.commandGoForward
            CopyLink -> SharedWords.commandCopyLink
            CopyGitBranch -> SharedWords.commandCopyGitBranch
            ToggleSidebar -> SharedWords.commandToggleSidebar
            ToggleListBoard -> SharedWords.commandToggleListBoard
            ToggleInsights -> SharedWords.commandToggleInsights
            ColumnLeft -> SharedWords.commandColumnLeft
            ColumnRight -> SharedWords.commandColumnRight
            MoveCardUp -> SharedWords.commandMoveCardUp
            MoveCardDown -> SharedWords.commandMoveCardDown
            MoveCardLeft -> SharedWords.commandMoveCardLeft
            MoveCardRight -> SharedWords.commandMoveCardRight
            CreateIssue -> SharedWords.commandCreateIssue
            OpenSearch -> SharedWords.commandOpenSearch
            GoInbox -> SharedWords.commandGoInbox
            GoMyIssues -> SharedWords.commandGoMyIssues
            GoTeam -> SharedWords.commandGoTeam
            GoProjects -> SharedWords.commandGoProjects
            GoViews -> SharedWords.commandGoViews
            GoCycles -> SharedWords.commandGoCycles
            GoInitiatives -> SharedWords.commandGoInitiatives
            SelectNext -> SharedWords.commandSelectNext
            SelectPrevious -> SharedWords.commandSelectPrevious
            ToggleSelect -> SharedWords.commandToggleSelect
            ExtendSelectionUp -> SharedWords.commandExtendUp
            ExtendSelectionDown -> SharedWords.commandExtendDown
            SelectAll -> SharedWords.commandSelectAll
            ClearSelection -> SharedWords.commandClearSelection
            OpenIssue -> SharedWords.commandOpenIssue
            CloseIssue -> SharedWords.commandCloseIssue
            PickStatus -> SharedWords.commandStatus
            PickAssignee -> SharedWords.commandAssign
            PickPriority -> SharedWords.commandPriority
            PickLabel -> SharedWords.commandLabels
            PickDue -> SharedWords.commandDue
            PickEstimate -> SharedWords.commandEstimate
            AddRelation -> SharedWords.commandAddRelation
            AddSubIssue -> SharedWords.commandAddSubIssue
            ToggleSubscribe -> SharedWords.commandSubscribe
            DuplicateIssue -> SharedWords.commandDuplicate
            CopyIssueId -> SharedWords.commandCopyId
            OpenIssueMenu -> SharedWords.commandIssueMenu
            Archive -> SharedWords.commandArchive
            DeleteIssue -> SharedWords.commandDelete
            TogglePeek -> SharedWords.commandPeek
            InboxToggleUnread -> SharedWords.commandInboxRead
            InboxSnooze -> SharedWords.commandSnooze
        }
}

/**
 * Where a key counts, each the desktop context of the same name (`desktop` is its exact text in
 * the keymap). Only [Global] keys count while a text field is being typed in.
 */
enum class Scope(val desktop: String) {
    /** Anywhere, even while typing. */
    Global("Tracklet"),

    /** Anywhere but in a text field, a menu or the peek. */
    App("Tracklet && !TextInput && !FxMenu && !FxPeek"),

    /** A page of issues, the inbox included. */
    List("IssueList && !TextInput"),

    /** The rows of a page of issues, or the inbox's. */
    Rows("IssueList && !Insights && !TextInput"),

    /** A list of issues, not a board nor the inbox: ranges of rows. */
    ListRows("IssueList && !Board && !Inbox && !Insights && !TextInput"),

    /** Every page of issues but the inbox. */
    AllRows("IssueList && !Inbox && !Insights && !TextInput"),

    /** A board of issues. */
    Board("IssueList && Board && !Insights && !TextInput"),

    /** The inbox's own keys, over those of [Rows]. */
    Inbox("IssueList && Inbox && !TextInput"),

    /** An issue's page. */
    Issue("IssueDetail && !TextInput");

    val whileTyping: Boolean get() = this == Global
}

/** One key of one command in one scope. */
data class Shortcut(val command: Command, val scope: Scope, val keys: KeyBinding)

/** The registry, and the keys each command shows. */
object Shortcuts {
    val all: List<Shortcut> = buildList {
        fun bind(scope: Scope, command: Command, vararg keys: String) =
            keys.forEach { add(Shortcut(command, scope, KeyBinding.parse(it))) }

        bind(Scope.Global, Command.OpenPalette, "cmd-k")
        bind(Scope.Global, Command.OpenSettings, "cmd-,")
        bind(Scope.Global, Command.OpenHelp, "cmd-/")
        bind(Scope.Global, Command.GoBack, "cmd-[")
        bind(Scope.Global, Command.GoForward, "cmd-]")
        bind(Scope.Global, Command.CopyLink, "cmd-alt-l")
        bind(Scope.Global, Command.CopyGitBranch, "cmd-shift-.")
        bind(Scope.App, Command.ToggleInsights, "cmd-shift-i")
        bind(Scope.App, Command.OpenHelp, "?", "shift-/")
        bind(Scope.App, Command.ToggleSidebar, "[")

        bind(Scope.List, Command.CreateIssue, "c")
        bind(Scope.List, Command.ToggleListBoard, "shift-v")
        bind(Scope.List, Command.OpenSearch, "/")
        bind(Scope.List, Command.GoInbox, "g i")
        bind(Scope.List, Command.GoMyIssues, "g m")
        bind(Scope.List, Command.GoTeam, "g v")
        bind(Scope.List, Command.GoProjects, "g p")
        bind(Scope.List, Command.GoViews, "g w")
        bind(Scope.List, Command.GoCycles, "g c")
        bind(Scope.List, Command.GoInitiatives, "g n")
        bind(Scope.List, Command.OpenSettings, "g s")

        bind(Scope.Rows, Command.SelectNext, "j", "down")
        bind(Scope.Rows, Command.SelectPrevious, "k", "up")
        bind(Scope.Rows, Command.ToggleSelect, "x")
        bind(Scope.Rows, Command.OpenIssue, "enter")
        bind(Scope.Rows, Command.TogglePeek, "space")
        bind(Scope.Rows, Command.ClearSelection, "escape")
        rowAndIssueKeys(Scope.Rows, ::bind)
        bind(Scope.Rows, Command.PickEstimate, "shift-e")
        bind(Scope.Rows, Command.Archive, "e")
        bind(Scope.ListRows, Command.ExtendSelectionUp, "shift-up")
        bind(Scope.ListRows, Command.ExtendSelectionDown, "shift-down")
        bind(Scope.AllRows, Command.SelectAll, "cmd-a")

        bind(Scope.Board, Command.ColumnLeft, "left")
        bind(Scope.Board, Command.ColumnRight, "right")
        bind(Scope.Board, Command.MoveCardUp, "shift-up")
        bind(Scope.Board, Command.MoveCardDown, "shift-down")
        bind(Scope.Board, Command.MoveCardLeft, "shift-left")
        bind(Scope.Board, Command.MoveCardRight, "shift-right")

        bind(Scope.Inbox, Command.InboxToggleUnread, "shift-u")
        bind(Scope.Inbox, Command.InboxSnooze, "h")

        bind(Scope.Issue, Command.CloseIssue, "escape")
        rowAndIssueKeys(Scope.Issue, ::bind)
        bind(Scope.Issue, Command.PickEstimate, "e")
    }

    /** The first key of `command` in `scope`, as menus and tooltips show it; null when it has none there. */
    fun keysFor(command: Command, scope: Scope): KeyBinding? =
        all.firstOrNull { it.command == command && it.scope == scope }?.keys

    /** Every shortcut that counts in `scopes`, the first scope's ahead, as the shortcuts sheet lists them. */
    fun inScopes(scopes: List<Scope>): List<Shortcut> = scopes.flatMap { scope -> all.filter { it.scope == scope } }
}

// What a row of a list and an issue's page both answer, with the same keys.
private fun rowAndIssueKeys(scope: Scope, bind: (Scope, Command, Array<out String>) -> Unit) {
    fun key(command: Command, vararg keys: String) = bind(scope, command, keys)
    key(Command.PickAssignee, "a")
    key(Command.PickStatus, "s")
    key(Command.PickPriority, "p")
    key(Command.PickLabel, "l")
    key(Command.PickDue, "d")
    key(Command.AddRelation, "r")
    key(Command.AddSubIssue, "shift-c")
    key(Command.ToggleSubscribe, "shift-s")
    key(Command.DuplicateIssue, "cmd-shift-d")
    key(Command.DeleteIssue, "cmd-backspace")
    key(Command.CopyIssueId, "cmd-shift-c")
    key(Command.OpenIssueMenu, "cmd-.")
}
