/**
 * The menu of one or more issues, the desktop app's (`crates/desktop/src/screens/menus/items.rs`):
 * what a right click, the "…" button or a long press shows, in the same order with the same keys.
 * The pages behind Status, Assign, Priority, Labels, Project and Cycle are the property pickers'
 * (`propertyOptions`); Copy's is here.
 */
package app.tavren.tracklet.presentation.menu

import app.tavren.tracklet.presentation.SharedWords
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
    val favorite: Boolean = false,
    /** Every one of them is the person's own, or they manage the workspace. */
    val mayDelete: Boolean = true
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

    if (facts.count > 1) add(MenuItem.Header(SharedWords.saidSelectedHeader(facts.count)))
    entry(IssueAction.Status, SharedWords.rowStatus, Command.PickStatus, page = true)
    entry(IssueAction.Assign, SharedWords.rowAssign, Command.PickAssignee, page = true)
    // The desktop shows "I" here, which no key is bound to; this shows none.
    if (!facts.onIssuePage) entry(IssueAction.AssignToMe, SharedWords.rowAssignToMe)
    entry(IssueAction.Priority, SharedWords.rowPriority, Command.PickPriority, page = true)
    entry(IssueAction.Labels, SharedWords.rowLabels, Command.PickLabel, page = true)
    entry(IssueAction.DueDate, SharedWords.rowDue, Command.PickDue)
    entry(IssueAction.Recurring, SharedWords.rowRecurring)
    entry(IssueAction.Remind, SharedWords.rowRemind)
    entry(IssueAction.Estimate, SharedWords.rowEstimate, Command.PickEstimate)
    entry(IssueAction.Project, SharedWords.rowProject, page = true)
    entry(IssueAction.Cycle, SharedWords.rowCycle, page = true)
    if (one && facts.hasParent) entry(IssueAction.RemoveParent, SharedWords.rowRemoveParent)
    // The issue's page has these in itself, so only a list's menu spends lines on them.
    if (one && !facts.onIssuePage) {
        entry(IssueAction.AddSubIssue, SharedWords.rowAddSubIssue, Command.AddSubIssue)
        entry(IssueAction.AddRelation, SharedWords.rowAddRelation, Command.AddRelation)
    }
    if (facts.subscribed) {
        entry(IssueAction.Unsubscribe, SharedWords.rowUnsubscribe, Command.ToggleSubscribe, separator = true)
    } else {
        entry(IssueAction.Subscribe, SharedWords.rowSubscribe, Command.ToggleSubscribe, separator = true)
    }
    if (one) {
        entry(IssueAction.Duplicate, SharedWords.rowDuplicate, Command.DuplicateIssue)
        if (facts.favorite) {
            entry(IssueAction.RemoveFavorite, SharedWords.rowUnfavorite)
        } else {
            entry(IssueAction.AddFavorite, SharedWords.rowFavorite)
        }
        entry(IssueAction.MoveToTeam, SharedWords.rowMoveToTeam)
        entry(IssueAction.Copy, SharedWords.rowCopy, page = true)
        if (!facts.onIssuePage) entry(IssueAction.Open, SharedWords.rowOpen, Command.OpenIssue)
    }
    if (facts.allArchived) {
        entry(IssueAction.Unarchive, SharedWords.rowUnarchive, separator = true)
    } else {
        // `e` archives from a list; on the issue's page it is the estimate's key.
        entry(
            IssueAction.Archive,
            SharedWords.rowArchive,
            Command.Archive.takeIf {
                !facts.onIssuePage
            },
            separator = true
        )
    }
    entry(IssueAction.Export, SharedWords.rowExport)
    if (facts.mayDelete) {
        entry(IssueAction.Delete, SharedWords.rowDelete, Command.DeleteIssue, destructive = true)
    }
}

/** The Copy page. */
fun copyMenu(): List<MenuItem.Entry> = listOf(
    MenuItem.Entry(IssueAction.CopyId, SharedWords.rowCopyId, Shortcuts.keysFor(Command.CopyIssueId, Scope.Rows)),
    MenuItem.Entry(IssueAction.CopyUrl, SharedWords.rowCopyUrl, Shortcuts.keysFor(Command.CopyLink, Scope.Global)),
    MenuItem.Entry(
        IssueAction.CopyBranch,
        SharedWords.rowCopyBranch,
        Shortcuts.keysFor(Command.CopyGitBranch, Scope.Global)
    ),
    MenuItem.Entry(IssueAction.CopyTitle, SharedWords.rowCopyTitle, null)
)
