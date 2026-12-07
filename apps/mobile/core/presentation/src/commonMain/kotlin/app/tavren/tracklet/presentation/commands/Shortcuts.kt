/**
 * The commands both apps can run from the keyboard, with the desktop app's keys. The registry is a
 * part of `crates/desktop/keymap.default.json`: the same key does the same thing in the same place,
 * and a test reads the desktop's file to keep it so. The apps bind it their own way (Compose key
 * events, SwiftUI shortcuts and menus) and show the keys from it.
 */
package app.tavren.tracklet.presentation.commands

/** What a key can ask for; `desktop` names the desktop's action. */
enum class Command(val desktop: String, val title: String) {
    OpenPalette("tracklet::OpenPalette", "Open command palette"),
    OpenSettings("settings::GoSettings", "Settings"),
    OpenHelp("tracklet::OpenHelp", "Keyboard shortcuts"),
    GoBack("tracklet::GoBack", "Go back"),
    GoForward("tracklet::GoForward", "Go forward"),
    CopyLink("tracklet::CopyLink", "Copy link"),
    CopyGitBranch("tracklet::CopyGitBranch", "Copy git branch name"),
    ToggleSidebar("tracklet::ToggleSidebar", "Show or hide the sidebar"),
    ToggleListBoard("tracklet::ToggleListBoard", "Switch between list and board"),
    ToggleInsights("insights::ToggleInsights", "Show or hide insights"),
    ColumnLeft("board::ColumnLeft", "Card in the column to the left"),
    ColumnRight("board::ColumnRight", "Card in the column to the right"),
    MoveCardUp("board::MoveCardUp", "Move the card up"),
    MoveCardDown("board::MoveCardDown", "Move the card down"),
    MoveCardLeft("board::MoveCardLeft", "Move the card to the left"),
    MoveCardRight("board::MoveCardRight", "Move the card to the right"),

    CreateIssue("tracklet::CreateIssue", "New issue"),
    OpenSearch("tracklet::OpenSearch", "Search"),
    GoInbox("tracklet::GoInbox", "Go to Inbox"),
    GoMyIssues("tracklet::GoMyIssues", "Go to My issues"),
    GoTeam("tracklet::GoTeam", "Go to the team's issues"),
    GoProjects("tracklet::GoProjects", "Go to Projects"),
    GoViews("tracklet::GoViews", "Go to Views"),
    GoCycles("tracklet::GoCycles", "Go to Cycles"),
    GoInitiatives("tracklet::GoInitiatives", "Go to Initiatives"),

    SelectNext("tracklet::SelectNext", "Next issue"),
    SelectPrevious("tracklet::SelectPrev", "Previous issue"),
    ToggleSelect("tracklet::ToggleSelect", "Select or unselect"),
    ExtendSelectionUp("list::ExtendSelectionUp", "Extend the selection up"),
    ExtendSelectionDown("list::ExtendSelectionDown", "Extend the selection down"),
    SelectAll("list::SelectAllIssues", "Select all"),
    ClearSelection("tracklet::ClearSelection", "Clear the selection"),
    OpenIssue("tracklet::OpenIssue", "Open issue"),
    CloseIssue("tracklet::CloseDetail", "Close issue"),

    PickStatus("tracklet::PickStatus", "Status"),
    PickAssignee("tracklet::PickAssignee", "Assign"),
    PickPriority("tracklet::PickPriority", "Priority"),
    PickLabel("tracklet::PickLabel", "Labels"),
    PickDue("issue::PickDue", "Set due date"),
    PickEstimate("issue::PickEstimate", "Set estimate"),
    AddRelation("issue::AddRelation", "Add relation"),
    AddSubIssue("issue::AddSubIssue", "Add sub-issue"),
    ToggleSubscribe("issue::ToggleSubscribe", "Subscribe or unsubscribe"),
    DuplicateIssue("issue::DuplicateIssue", "Duplicate"),
    CopyIssueId("issue::CopyIssueId", "Copy ID"),
    OpenIssueMenu("issue::OpenIssueMenu", "Issue actions"),
    Archive("tracklet::ArchiveSelected", "Archive"),
    DeleteIssue("issue::DeleteIssue", "Delete"),
    TogglePeek("fx::TogglePeek", "Peek at the issue"),

    InboxToggleUnread("tracklet::InboxToggleUnread", "Mark read or unread"),
    InboxSnooze("tracklet::InboxSnooze", "Snooze")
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
