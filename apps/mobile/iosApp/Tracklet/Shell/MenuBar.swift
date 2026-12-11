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
            entry(SharedWords.shared.navNewIssue, .createIssue)
        }
        CommandGroup(replacing: .appSettings) {
            entry(SharedWords.shared.menuSettings, .openSettings, keys: .global)
        }
        CommandMenu(SharedWords.shared.menuGo) {
            entry(SharedWords.shared.menuPalette, .openPalette, keys: .global)
            entry(SharedWords.shared.navBack, .goBack, keys: .global)
            Divider()
            entry(SharedWords.shared.navInbox, .goInbox)
            entry(SharedWords.shared.navMyIssues, .goMyIssues)
            entry(SharedWords.shared.navProjects, .goProjects)
            entry(SharedWords.shared.navViews, .goViews)
            entry(SharedWords.shared.navTeams, .goTeam)
            entry(SharedWords.shared.navSearch, .openSearch)
        }
        CommandMenu(SharedWords.shared.menuIssue) {
            entry(SharedWords.shared.menuStatus, .pickStatus)
            entry(SharedWords.shared.menuAssign, .pickAssignee)
            entry(SharedWords.shared.menuPriority, .pickPriority)
            entry(SharedWords.shared.menuLabels, .pickLabel)
            entry(SharedWords.shared.menuDue, .pickDue)
            entry(SharedWords.shared.menuEstimate, .pickEstimate)
            Divider()
            entry(SharedWords.shared.commandDuplicate, .duplicateIssue, keys: .rows)
            entry(SharedWords.shared.commandCopyId, .copyIssueId, keys: .rows)
            entry(SharedWords.shared.commandCopyLink, .copyLink, keys: .global)
            Divider()
            entry(SharedWords.shared.commandArchive, .archive)
            entry(SharedWords.shared.commandDelete, .deleteIssue, keys: .rows)
        }
        CommandGroup(after: .textEditing) {
            entry(SharedWords.shared.menuSelectAll, .selectAll, keys: .allRows)
        }
        CommandGroup(replacing: .help) {
            entry(SharedWords.shared.commandOpenHelp, .openHelp, keys: .global)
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
