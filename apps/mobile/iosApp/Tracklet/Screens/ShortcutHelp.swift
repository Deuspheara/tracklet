/// The keyboard shortcuts (`?` or ⌘/), read from the shared registry so that they cannot drift
/// from what the keys do: the desktop's help sheet, with the iPad's symbols.

@preconcurrency import Shared
import SwiftUI

struct ShortcutHelp: View {
    let onClose: () -> Void
    @State private var query = ""

    var body: some View {
        SheetFrame(title: SharedWords.shared.commandOpenHelp, onClose: onClose, detents: [.large]) {
            List {
                ForEach(shown, id: \.name) { group in
                    Section(group.name) {
                        ForEach(group.rows, id: \.title) { row in
                            HStack {
                                Text(row.title)
                                Spacer()
                                Text(row.keys)
                                    .font(.body.monospaced())
                                    .foregroundStyle(.secondary)
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                }
            }
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always))
            .overlay {
                if shown.isEmpty { ContentUnavailableView.search(text: query) }
            }
        }
    }

    private var shown: [HelpGroup] {
        let words = query.trimmingCharacters(in: .whitespaces)
        guard !words.isEmpty else { return HelpGroup.all }
        return HelpGroup.all.compactMap { group in
            let rows = group.rows.filter {
                $0.title.localizedCaseInsensitiveContains(words) || $0.keys.localizedCaseInsensitiveContains(words)
            }
            return rows.isEmpty ? nil : HelpGroup(name: group.name, rows: rows)
        }
    }
}

/// The shortcuts under one heading; a command with several keys is one row ("J or ↓").
struct HelpGroup {
    let name: String
    let rows: [(title: String, keys: String)]

    /// Every heading, in the order the sheet lists them. The scopes of rows are one heading for a
    /// person: which rows count where is the screens' business.
    static var all: [HelpGroup] {
        let headings: [(String, [Scope])] = [
            (SharedWords.shared.groupAnywhere, [.global, .app]),
            (SharedWords.shared.groupLists, [.list]),
            (SharedWords.shared.groupListIssues, [.rows, .listRows, .allRows]),
            (SharedWords.shared.navInbox, [.inbox]),
            (SharedWords.shared.menuIssue, [.issue]),
        ]
        // Only what the iPad does yet: no palette, sidebar, forward or branch names, and a list
        // leaves relations, sub-issues and subscribing to the issue's page.
        func answered(_ shortcut: Shortcut) -> Bool {
            let nowhere: [Shared.Command] = [
                .toggleSidebar, .goForward, .copyGitBranch, .openIssueMenu,
            ]
            let notInLists: [Shared.Command] = [.addRelation, .addSubIssue, .toggleSubscribe]
            if nowhere.contains(shortcut.command) { return false }
            return shortcut.scope == .issue || !notInLists.contains(shortcut.command)
        }
        return headings.map { name, scopes in
            var order: [Shared.Command] = []
            var keys: [Shared.Command: [String]] = [:]
            for shortcut in KeyRegistry.shared.inScopes(scopes: scopes) where answered(shortcut) {
                if keys[shortcut.command] == nil { order.append(shortcut.command) }
                let label = shortcut.keys.label(style: .apple)
                if keys[shortcut.command, default: []].contains(label) == false {
                    keys[shortcut.command, default: []].append(label)
                }
            }
            return HelpGroup(
                name: name,
                rows: order.map { ($0.title, keys[$0, default: []].joined(separator: String(localized: "phone.search.keysOr"))) }
            )
        }
    }
}
