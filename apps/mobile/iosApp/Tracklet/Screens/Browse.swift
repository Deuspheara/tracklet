@preconcurrency import Shared
import SwiftUI

/// One of the switcher's lists: favorites, projects, views or teams.
struct BrowseScreen: View {
    @Environment(\.dynamicTypeSize) private var textSize
    @ScaledMetric(relativeTo: .body) private var iconWidth: CGFloat = 24
    let section: BrowseSection
    @State private var owner = ScreenOwner()
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide

    var body: some View {
        let model = owner.models.browse(section: section)
        let name = section.title
        Observed(model.state) { state in
            List {
                ForEach(state.groups, id: \.name) { group in
                    Section {
                        ForEach(group.rows, id: \.self) { row in
                            line(row)
                        }
                    } header: {
                        if !group.name.isEmpty { Text(group.name).textCase(nil) }
                    }
                }
                if let failure = state.failure, !state.groups.isEmpty {
                    FailureRow(failure: failure) { model.refresh() }
                }
            }
            .canvasList()
            .overlay {
                if state.groups.isEmpty {
                    QuietScreen(title: emptyWords(state)) {
                        if state.failure != nil { Button(SharedWords.shared.listRetry) { model.refresh() } }
                    }
                    .allowsHitTesting(state.failure != nil)
                }
            }
            .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    if !wide { ComposeButton() }
                    Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                        Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                    }
                }
            }
            .wideTitle(name, symbol: symbol(of: section), wide: wide)
        }
        .navigationTitle(name)
        .askingAgain { model.shown() }
    }

    private func emptyWords(_ state: BrowseState) -> String {
        if state.loading { return SharedWords.shared.pageLoading }
        if let failure = state.failure { return failure.words }
        return section == .favorites ? SharedWords.shared.browseFavoritesHere : section.emptyWords
    }

    private func line(_ row: BrowseRow) -> some View {
        Button {
            router.open(row.target, from: pane)
        } label: {
            HStack(spacing: 12) {
                if row.target.kind == .project {
                    ProjectMark(icon: row.icon, color: row.color, size: iconWidth - 2, name: row.target.kind.label())
                        .frame(width: iconWidth)
                } else {
                    Image(systemName: symbol(of: row.target.kind))
                        .foregroundStyle(row.color.isEmpty ? Color.secondary : Color(server: row.color))
                        .frame(width: iconWidth)
                        .accessibilityLabel(row.target.kind.label())
                }
                // At the largest text the detail goes under the name: side by side, both are cut.
                let large = textSize.isAccessibilitySize
                let words = large
                    ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2))
                    : AnyLayout(HStackLayout(spacing: 8))
                words {
                    Text(row.target.name).foregroundStyle(.primary).lineLimit(large ? 3 : 1)
                    if !large { Spacer(minLength: 0) }
                    if !row.detail.isEmpty {
                        Text(row.detail).font(.subheadline).foregroundStyle(.secondary).lineLimit(large ? 2 : 1)
                    }
                }
                if large { Spacer(minLength: 0) }
            }
            .frame(minHeight: 36)
            .contentShape(Rectangle())
            .pointerRow()
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }
}

/// The sidebar's symbol of one of the switcher's lists.
func symbol(of section: BrowseSection) -> String {
    switch section {
    case .projects: "cube"
    case .views: "square.stack.3d.up"
    case .teams: "person.2"
    case .favorites: "star"
    }
}
