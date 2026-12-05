/**
 * The menu of one or more issues, the desktop app's (`crates/desktop/src/screens/menus/items.rs`):
 * what a right click, the "…" button or a long press shows, in the same order with the same keys.
 * The pages behind Status, Assign, Priority, Labels, Project and Cycle are the property pickers'
 * (`propertyOptions`); Copy's is here.
 */
package app.tavren.tracklet.presentation.menu

import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.commands.KeyBinding
import app.tavren.tracklet.presentation.commands.Scope
import app.tavren.tracklet.presentation.commands.Shortcuts

/** What an entry of the menu does. */
enum class IssueAction {
    Status,
    Assign,
    AssignToMe,
    Priority,
    Labels,
    DueDate,
    Recurring,
    Remind,
    Estimate,
    Project,
    Cycle,
    RemoveParent,
    AddSubIssue,
    AddRelation,
    Subscribe,
    Unsubscribe,
    Duplicate,
    AddFavorite,
    RemoveFavorite,
    MoveToTeam,
    Copy,
    Open,
    Archive,
    Unarchive,
    Export,
    Delete,
    CopyId,
    CopyUrl,
    CopyBranch,
    CopyTitle
}

/** One line of the menu. */
sealed interface MenuItem {
    /** "3 issues selected", above the entries. */
    data class Header(val text: String) : MenuItem

    data class Entry(
        val action: IssueAction,
        val title: String,
        /** The key that does the same, where the menu is open; null when there is none. */
        val keys: KeyBinding?,
        /** It opens a page of choices rather than acting. */
        val opensPage: Boolean = false,
        /** A line is drawn under it. */
        val separatorAfter: Boolean = false,
        val destructive: Boolean = false
    ) : MenuItem
}

/** What the menu needs to know of its issues. */
data class MenuFacts(
    /** How many issues it acts on. */
    val count: Int,
    /** Open from the issue's own page rather than from a list. */
    val onIssuePage: Boolean,
    val allArchived: Boolean = false,
    val hasParent: Boolean = false,
    val subscribed: Boolean = false,
    val favorite: Boolean = false
)

/** The menu's entries, for `facts`. */
fun issueMenu(facts: MenuFacts): List<MenuItem> = buildList {
    val scope = if (facts.onIssuePage) Scope.Issue else Scope.Rows
    val one = facts.count == 1
    fun entry(
        action: IssueAction,
        title: String,
        command: Command? = null,
        page: Boolean = false,
        separator: Boolean = false,
        destructive: Boolean = false
    ) = add(MenuItem.Entry(action, title, command?.let { Shortcuts.keysFor(it, scope) }, page, separator, destructive))

    if (facts.count > 1) add(MenuItem.Header("${facts.count} issues selected"))
    entry(IssueAction.Status, "Status", Command.PickStatus, page = true)
    entry(IssueAction.Assign, "Assign", Command.PickAssignee, page = true)
    // The desktop shows "I" here, which no key is bound to; this shows none.
    if (!facts.onIssuePage) entry(IssueAction.AssignToMe, "Assign to me")
    entry(IssueAction.Priority, "Priority", Command.PickPriority, page = true)
    entry(IssueAction.Labels, "Labels", Command.PickLabel, page = true)
    entry(IssueAction.DueDate, "Set due date", Command.PickDue)
    entry(IssueAction.Recurring, "Make recurring")
    entry(IssueAction.Remind, "Remind me")
    entry(IssueAction.Estimate, "Set estimate", Command.PickEstimate)
    entry(IssueAction.Project, "Add to project", page = true)
    entry(IssueAction.Cycle, "Cycle", page = true)
    if (one && facts.hasParent) entry(IssueAction.RemoveParent, "Remove parent")
    // The issue's page has these in itself, so only a list's menu spends lines on them.
    if (one && !facts.onIssuePage) {
        entry(IssueAction.AddSubIssue, "Add sub-issue", Command.AddSubIssue)
        entry(IssueAction.AddRelation, "Add relation…", Command.AddRelation)
    }
    if (facts.subscribed) {
        entry(IssueAction.Unsubscribe, "Unsubscribe", Command.ToggleSubscribe, separator = true)
    } else {
        entry(IssueAction.Subscribe, "Subscribe", Command.ToggleSubscribe, separator = true)
    }
    if (one) {
        entry(IssueAction.Duplicate, "Duplicate", Command.DuplicateIssue)
        if (facts.favorite) {
            entry(IssueAction.RemoveFavorite, "Remove from favorites")
        } else {
            entry(IssueAction.AddFavorite, "Add to favorites")
        }
        entry(IssueAction.MoveToTeam, "Move to team…")
        entry(IssueAction.Copy, "Copy", page = true)
        if (!facts.onIssuePage) entry(IssueAction.Open, "Open issue", Command.OpenIssue)
    }
    if (facts.allArchived) {
        entry(IssueAction.Unarchive, "Unarchive", separator = true)
    } else {
        // `e` archives from a list; on the issue's page it is the estimate's key.
        entry(IssueAction.Archive, "Archive", Command.Archive.takeIf { !facts.onIssuePage }, separator = true)
    }
    entry(IssueAction.Export, "Export as CSV…")
    entry(IssueAction.Delete, "Delete…", Command.DeleteIssue, destructive = true)
}

/** The Copy page. */
fun copyMenu(): List<MenuItem.Entry> = listOf(
    MenuItem.Entry(IssueAction.CopyId, "Copy ID", Shortcuts.keysFor(Command.CopyIssueId, Scope.Rows)),
    MenuItem.Entry(IssueAction.CopyUrl, "Copy URL", Shortcuts.keysFor(Command.CopyLink, Scope.Global)),
    MenuItem.Entry(
        IssueAction.CopyBranch,
        "Copy git branch name",
        Shortcuts.keysFor(Command.CopyGitBranch, Scope.Global)
    ),
    MenuItem.Entry(IssueAction.CopyTitle, "Copy title", null)
)
