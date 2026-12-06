/// The iPad's menu bar, and the list a held Command key shows: the registry's commands with their
/// keys. What a menu does goes to the screen in front (`Keyboard`) or to the window's
/// places (`Router`); an entry neither can answer is greyed out.

@preconcurrency import Shared
import SwiftUI

struct MenuBar: Commands {
    @FocusedValue(\.router) private var router
    /// Set by `RootView`: the scene's commands are built outside its views.
    let keyboard: Keyboard

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            entry("New issue", .createIssue)
        }
        CommandGroup(replacing: .appSettings) {
            entry("Settings…", .openSettings, keys: .global)
        }
        CommandMenu("Go") {
            entry("Command palette", .openPalette, keys: .global)
            entry("Back", .goBack, keys: .global)
            Divider()
            entry("Inbox", .goInbox)
            entry("My issues", .goMyIssues)
            entry("Projects", .goProjects)
            entry("Views", .goViews)
            entry("Teams", .goTeam)
            entry("Search", .openSearch)
        }
        CommandMenu("Issue") {
            entry("Status…", .pickStatus)
            entry("Assign…", .pickAssignee)
            entry("Priority…", .pickPriority)
            entry("Labels…", .pickLabel)
            entry("Set due date…", .pickDue)
            entry("Set estimate…", .pickEstimate)
            Divider()
            entry("Duplicate", .duplicateIssue, keys: .rows)
            entry("Copy ID", .copyIssueId, keys: .rows)
            entry("Copy link", .copyLink, keys: .global)
            Divider()
            entry("Archive", .archive)
            entry("Delete", .deleteIssue, keys: .rows)
        }
        CommandGroup(after: .textEditing) {
            entry("Select all issues", .selectAll, keys: .allRows)
        }
        CommandGroup(replacing: .help) {
            entry("Keyboard shortcuts", .openHelp, keys: .global)
        }
    }

    /// One entry: the screen's answer first, then the window's. Its key is shown only when it has
    /// Command or Option, since a letter alone belongs to the screen.
    private func entry(_ title: String, _ command: Shared.Command, keys scope: Scope? = nil) -> some View {
        Button(title) { _ = run(command) }
            .keyboardShortcut(scope.flatMap { KeyRegistry.shared.menuShortcut(command, $0) })
            .disabled(!can(command))
    }

    private func run(_ command: Shared.Command) -> Bool {
        if command == .openHelp {
            keyboard.helping = true
            return true
        }
        if keyboard.run(command) { return true }
        return router?.run(command, keyboard: keyboard) ?? false
    }

    /// Whether anything in front answers `command`: the window's places always do some.
    private func can(_ command: Shared.Command) -> Bool {
        guard isPad else { return false }
        return switch command {
        case .openHelp: true
        case .createIssue, .openSettings, .goInbox, .goMyIssues, .goProjects, .goViews, .openSearch:
            router != nil
        case .openPalette: router?.wide ?? false
        case .goTeam: router.map { !$0.wide } ?? false
        case .goBack: router?.canGoBack ?? false
        default: !keyboard.front.isEmpty
        }
    }
}
