@preconcurrency import Shared
import SwiftUI

/// The iPad's command palette, as in the TRK-228 prototype (style v2): a glass panel with 30 pt
/// corners over a dimmed window, a field, and what it finds. Without words it lists where to go
/// and what to do; with words, those that match and the workspace's issues, projects, views and
/// teams, as Search finds them. The arrows choose, Return runs, Escape closes. The sidebar's
/// search button opens it, and ⌘K once the menu bar has it (TRK-221).
struct CommandPalette: View {
    let sidebarOpen: Bool
    let toggleSidebar: () -> Void
    @Environment(Router.self) private var router
    @State private var owner = ScreenOwner()
    @State private var words = ""
    @State private var at = 0
    @FocusState private var typing: Bool

    var body: some View {
        let model = owner.models.search()
        Observed(model.state) { state in
            let listed = self.items(state)
            ZStack(alignment: .top) {
                Color.black.opacity(0.22)
                    .ignoresSafeArea()
                    .onTapGesture(perform: close)
                    .accessibilityHidden(true)
                panel(listed)
                    .frame(maxWidth: LayoutTokens.paletteWidth)
                    .padding(.horizontal, 24)
                    .padding(.top, 64)
            }
        }
        .onChange(of: words) { _, now in
            model.type(words: now)
            at = 0
        }
        .onAppear {
            model.type(words: "")
            typing = true
        }
    }

    private func panel(_ items: [Item]) -> some View {
        VStack(spacing: 0) {
            TextField("Type a command or search…", text: $words)
                .font(.title3)
                .textFieldStyle(.plain)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .focused($typing)
                .submitLabel(.go)
                .onSubmit { run(items, at) }
                .onKeyPress(.downArrow) {
                    at = min(at + 1, max(items.count - 1, 0))
                    return .handled
                }
                .onKeyPress(.upArrow) {
                    at = max(at - 1, 0)
                    return .handled
                }
                .onKeyPress(.escape) {
                    close()
                    return .handled
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
            Divider()
            ScrollViewReader { scroller in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                            if index == 0 || items[index - 1].group != item.group {
                                Text(item.group)
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(Palette.textTertiary)
                                    .padding(.horizontal, 14)
                                    .padding(.top, 10)
                                    .padding(.bottom, 4)
                                    .accessibilityAddTraits(.isHeader)
                            }
                            line(item, on: index == at) { run(items, index) }
                                .id(item.id)
                        }
                        if items.isEmpty {
                            Text("No results")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .padding(16)
                        }
                    }
                    .padding(6)
                }
                .frame(maxHeight: 420)
                .fixedSize(horizontal: false, vertical: true)
                .onChange(of: at) { _, now in
                    if items.indices.contains(now) { scroller.scrollTo(items[now].id) }
                }
            }
        }
        .glassRect(cornerRadius: 30)
        .shadow(color: .black.opacity(0.3), radius: 40, y: 20)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
    }

    private func line(_ item: Item, on: Bool, run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack(spacing: 10) {
                item.icon.frame(width: 20)
                Text(item.title).font(.subheadline).foregroundStyle(.primary).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: 42)
            .background {
                if on { RoundedRectangle(cornerRadius: 14).fill(Palette.sidebarActive) }
            }
            .contentShape(RoundedRectangle(cornerRadius: 14))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func run(_ items: [Item], _ index: Int) {
        guard items.indices.contains(index) else { return }
        let item = items[index]
        close()
        item.run()
    }

    private func close() {
        router.paletteShown = false
    }

    // MARK: What it lists

    private struct Item: Identifiable {
        let id: String
        let group: String
        let title: String
        let icon: AnyView
        let run: () -> Void
    }

    private func items(_ state: SearchState) -> [Item] {
        let typed = words.trimmingCharacters(in: .whitespaces)
        let commands = commands().filter { typed.isEmpty || matches($0.title, typed) }
        // Without words Search lists what was seen last.
        let hits = state.hits.prefix(typed.isEmpty ? 5 : 20).map { hit in
            Item(
                id: "hit-\(hit.target.kind.name)-\(hit.target.id)",
                group: typed.isEmpty ? "Recently viewed" : group(of: hit.target.kind),
                title: hit.target.name,
                icon: icon(of: hit),
                run: { open(hit.target) }
            )
        }
        // Search's hits come grouped by kind already; commands first when nothing is typed.
        return typed.isEmpty ? commands + hits : hits + commands
    }

    private func commands() -> [Item] {
        func go(_ spot: Spot, _ title: String, _ symbol: String) -> Item {
            Item(id: "go-\(title)", group: "Go to", title: title, icon: glyph(symbol)) { router.spot = spot }
        }
        return [
            go(.inbox, "Inbox", "tray"),
            go(.myIssues, "My issues", "dot.viewfinder"),
            go(.projects, "Projects", "cube"),
            go(.views, "Views", "square.stack.3d.up"),
            go(.search, "Search", "magnifyingglass"),
            Item(id: "new", group: "General", title: "New issue", icon: glyph("square.and.pencil")) {
                router.compose()
            },
            Item(
                id: "sidebar",
                group: "General",
                title: sidebarOpen ? "Fold the sidebar" : "Open the sidebar",
                icon: glyph("sidebar.left"),
                run: toggleSidebar
            ),
            Item(id: "settings", group: "General", title: "Settings", icon: glyph("gearshape")) {
                router.configuring = true
            },
        ]
    }

    /// An issue opens beside the list in front; a project, a view or a team in its own place.
    private func open(_ target: Favorite) {
        switch target.kind {
        case .issue: break
        case .project: router.spot = .projects
        case .view: router.spot = .views
        case .team:
            router.spot = .team(target.id)
            return
        }
        router.open(target, from: .list)
    }

    private func group(of kind: FavoriteKind) -> String {
        switch kind {
        case .issue: "Issues"
        case .project: "Projects"
        case .view: "Views"
        case .team: "Teams"
        }
    }

    private func icon(of hit: Hit) -> AnyView {
        if let status = hit.status {
            return AnyView(StatusGlyph(kind: status.kind, name: status.name))
        }
        return AnyView(
            Image(systemName: symbol(of: hit.target.kind))
                .foregroundStyle(hit.color.isEmpty ? Color.secondary : Color(server: hit.color))
        )
    }

    private func glyph(_ symbol: String) -> AnyView {
        AnyView(Image(systemName: symbol).foregroundStyle(.secondary))
    }

    private func matches(_ title: String, _ typed: String) -> Bool {
        title.range(of: typed, options: [.caseInsensitive, .diacriticInsensitive]) != nil
    }
}
