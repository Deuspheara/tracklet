@preconcurrency import Shared
import SwiftUI

/// The iPad's command palette (⌘K), as in the TRK-228 prototype (style v2) and the desktop app's
/// (`crates/desktop/src/app/actions/palette.rs`): a glass panel with 30 pt corners over a dimmed
/// window, the issue it acts on in a pill above the field, then what it offers. The entries and
/// their order come from the shared palette (`presentation/palette/Palette.kt`): the actions on
/// the issue in front first, then going somewhere, creating, and every project, view and team by
/// name; typed words keep the best eight by the desktop's fuzzy match. From two characters the
/// issues found by the shared search follow. Each entry shows its key from the shared registry
/// (`Shortcuts.kt`). Arrows choose, Return runs, Escape closes.
///
/// The issue's actions run as their keys do, through the screen in front (`\.runCommand`); while
/// nothing answers commands, they are left out.
struct CommandPalette: View {
    let sidebarOpen: Bool
    let toggleSidebar: () -> Void
    @Environment(Router.self) private var router
    @Environment(\.runCommand) private var runCommand
    @State private var owner = ScreenOwner()
    @State private var words = ""
    @State private var at = 0
    @FocusState private var typing: Bool

    var body: some View {
        let search = owner.models.search()
        let projects = owner.models.browse(section: .projects)
        let views = owner.models.browse(section: .views)
        let teams = owner.models.browse(section: .teams)
        Observed(search.state) { found in
            Observed(projects.state) { projects in
                Observed(views.state) { views in
                    Observed(teams.state) { teams in
                        palette(
                            places: rows(projects) + rows(views) + rows(teams),
                            found: found
                        )
                    }
                }
            }
        }
        .onChange(of: words) { _, now in
            // The shared search looks for issues from two characters, as the desktop's does.
            search.type(words: now.trimmingCharacters(in: .whitespaces).count >= 2 ? now : "")
            at = 0
        }
        .onAppear {
            search.look(type: .issues)
            search.type(words: "")
            for model in [projects, views, teams] { model.shown() }
            typing = true
        }
    }

    private func palette(places: [BrowseRow], found: SearchState) -> some View {
        let items = items(places: places, found: found)
        return GeometryReader { space in
            ZStack(alignment: .top) {
                Color.black.opacity(0.22)
                    .ignoresSafeArea()
                    .onTapGesture(perform: close)
                    .accessibilityHidden(true)
                // The list ends above the on-screen keyboard when there is no hardware one.
                panel(items, listHeight: min(440, max(120, space.size.height - 64 - 24 - 120)))
                    .frame(maxWidth: LayoutTokens.paletteWidth)
                    .padding(.horizontal, 24)
                    .padding(.top, 64)
                    .frame(maxWidth: .infinity)
            }
        }
    }

    // MARK: Drawing

    private func panel(_ items: [Item], listHeight: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if let issue = issueInFront {
                IssuePill(id: issue).padding(.horizontal, 16).padding(.top, 14)
            }
            field(items)
            Divider()
            ScrollViewReader { scroller in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                            if index == 0 || items[index - 1].group != item.group {
                                heading(item.group)
                            }
                            line(item, on: index == at) { run(items, index) }
                                .id(item.id)
                        }
                        if items.isEmpty {
                            Text(SharedWords.shared.navNoResults)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .padding(16)
                        }
                    }
                    .padding(6)
                }
                .frame(maxHeight: listHeight)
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

    private func field(_ items: [Item]) -> some View {
        TextField(SharedWords.shared.navTypeCommand, text: $words)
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
    }

    private func heading(_ group: String) -> some View {
        Text(group)
            .font(.caption.weight(.medium))
            .foregroundStyle(Palette.textTertiary)
            .padding(.horizontal, 14)
            .padding(.top, 10)
            .padding(.bottom, 4)
            .accessibilityAddTraits(.isHeader)
    }

    private func line(_ item: Item, on: Bool, run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack(spacing: 10) {
                item.icon.frame(width: 20)
                Text(item.title).font(.subheadline).foregroundStyle(.primary).lineLimit(1)
                Spacer(minLength: 0)
                if !item.keys.isEmpty { KeyCaps(label: item.keys) }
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
        .accessibilityHint(item.keys.isEmpty ? "" : SharedWords.shared.navShortcut(keys: item.keys))
    }

    private func run(_ items: [Item], _ index: Int) {
        guard items.indices.contains(index) else { return }
        let item = items[index]
        close()
        // The screen in front gets the keyboard back before the command reaches it.
        DispatchQueue.main.async { item.run() }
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
        let keys: String
        let run: () -> Void
    }

    /// The issue the palette acts on: the one beside the list, or the favorite in front.
    private var issueInFront: String? {
        if case .favorite(.issue(let id)) = router.spot { return id }
        if case .issue(let id) = router.detail(of: router.spot) { return id }
        return nil
    }

    private func items(places: [BrowseRow], found: SearchState) -> [Item] {
        var known: [String: Item] = [:]
        var entries: [PaletteEntry] = []
        func add(_ item: Item, _ group: PaletteGroup) {
            known[item.id] = item
            entries.append(PaletteEntry(id: item.id, title: item.title, group: group, hint: item.keys))
        }
        if issueInFront != nil, let runCommand {
            for command in issueActions {
                add(action(command, scope: .issue, group: SharedWords.shared.menuIssue, run: runCommand), .issueAction)
            }
        }
        for item in general() { add(item, .other) }
        for row in places { add(place(row), .other) }
        let typed = words.trimmingCharacters(in: .whitespaces)
        let shown = PaletteKt.paletteResults(entries: entries, query: typed, issueInFront: issueInFront != nil)
            .compactMap { known[$0.id] }
        guard typed.count >= 2 else { return shown }
        // The issues the shared search found, after the commands, as on the desktop.
        let issues = found.hits.filter { $0.target.kind == .issue }.prefix(Int(PaletteKt.PALETTE_SHOWN)).map { hit in
            Item(
                id: "issue-\(hit.target.id)",
                group: SharedWords.shared.navIssues,
                title: hit.target.name,
                icon: icon(of: hit),
                keys: "",
                run: { open(hit.target) }
            )
        }
        return shown + issues
    }

    /// The actions on an issue, in the desktop's palette order.
    private var issueActions: [Shared.Command] {
        typealias C = Shared.Command
        return [
            C.pickStatus, C.pickAssignee, C.pickPriority, C.pickLabel, C.pickDue, C.pickEstimate,
            C.addSubIssue, C.addRelation, C.toggleSubscribe, C.copyIssueId, C.copyLink,
            C.duplicateIssue, C.deleteIssue,
        ]
    }

    private func action(
        _ command: Shared.Command,
        scope: Scope,
        group: String,
        run: @escaping (Shared.Command) -> Bool
    ) -> Item {
        Item(
            id: "command-\(command.name)",
            group: group,
            title: command.title,
            icon: glyph(commandSymbol(command)),
            keys: keys(command, scope),
            run: { _ = run(command) }
        )
    }

    /// Going somewhere and the window's own commands.
    private func general() -> [Item] {
        func go(_ spot: Spot, _ command: Shared.Command, _ symbol: String) -> Item {
            Item(
                id: "go-\(command.name)",
                group: SharedWords.shared.groupGoTo,
                title: command.title,
                icon: glyph(symbol),
                keys: keys(command, .list),
                run: { router.spot = spot }
            )
        }
        func other(_ id: String, _ title: String, _ symbol: String, _ keys: String, _ run: @escaping () -> Void) -> Item {
            Item(id: id, group: SharedWords.shared.groupGeneral, title: title, icon: glyph(symbol), keys: keys, run: run)
        }
        var items = [
            go(.inbox, .goInbox, "tray"),
            go(.myIssues, .goMyIssues, "dot.viewfinder"),
            go(.projects, .goProjects, "cube"),
            go(.views, .goViews, "square.stack.3d.up"),
            Item(
                id: "go-cycles", group: SharedWords.shared.groupGoTo, title: SharedWords.shared.commandGoCycles,
                icon: glyph("arrow.triangle.2.circlepath"), keys: "", run: { router.spot = .cycles }
            ),
            go(.search, .openSearch, "magnifyingglass"),
            Item(
                id: "go-triage", group: SharedWords.shared.groupGoTo, title: SharedWords.shared.menuGoTriage,
                icon: glyph("tray.and.arrow.down"), keys: "", run: { router.spot = .triage }
            ),
            Item(
                id: "go-archive", group: SharedWords.shared.groupGoTo, title: SharedWords.shared.menuGoArchive,
                icon: glyph("archivebox"), keys: "", run: { router.spot = .archive }
            ),
            other("new", Shared.Command.createIssue.title, "square.and.pencil", keys(.createIssue, .list)) {
                router.compose()
            },
            other(
                "sidebar",
                sidebarOpen ? SharedWords.shared.menuHideSidebar : SharedWords.shared.menuShowSidebar,
                "sidebar.left",
                keys(.toggleSidebar, .app),
                toggleSidebar
            ),
            other("settings", Shared.Command.openSettings.title, "gearshape", keys(.openSettings, .global)) {
                router.configuring = true
            },
        ]
        if let runCommand {
            items.append(action(.openHelp, scope: .global, group: SharedWords.shared.groupGeneral, run: runCommand))
        }
        return items
    }

    /// A project, a view or a team by its name: it opens in its place of the sidebar.
    private func place(_ row: BrowseRow) -> Item {
        let target = row.target
        let group = switch target.kind {
        case .project: SharedWords.shared.foundProjects
        case .view: SharedWords.shared.foundViews
        case .team: SharedWords.shared.foundTeams
        case .issue: SharedWords.shared.foundIssues
        }
        return Item(
            id: "\(target.kind.name)-\(target.id)",
            group: group,
            title: target.name,
            icon: target.kind == .project
                ? AnyView(ProjectMark(icon: row.icon, color: row.color, size: 20))
                : AnyView(
                    Image(systemName: symbol(of: target.kind))
                        .foregroundStyle(row.color.isEmpty ? Color.secondary : Color(server: row.color))
                ),
            keys: "",
            run: { open(target) }
        )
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

    private func rows(_ state: BrowseState) -> [BrowseRow] {
        state.groups.flatMap(\.rows)
    }

    /// The key of `command` where it counts, as the iPad's menus write it.
    private func keys(_ command: Shared.Command, _ scope: Scope) -> String {
        Shortcuts_.shared.keysFor(command: command, scope: scope)?.label(style: .apple) ?? ""
    }

    private func icon(of hit: Hit) -> AnyView {
        if let status = hit.status {
            return AnyView(StatusGlyph(kind: status.kind, name: status.name))
        }
        if hit.target.kind == .project {
            return AnyView(ProjectMark(icon: Companions.shared.icon(id: hit.target.id), color: hit.color, size: 20))
        }
        return glyph(symbol(of: hit.target.kind))
    }

    private func glyph(_ symbol: String) -> AnyView {
        AnyView(Image(systemName: symbol).foregroundStyle(.secondary))
    }

    private func commandSymbol(_ command: Shared.Command) -> String {
        switch command {
        case .pickStatus: "circle.dashed"
        case .pickAssignee: "person.crop.circle"
        case .pickPriority: "chart.bar"
        case .pickLabel: "tag"
        case .pickDue: "calendar"
        case .pickEstimate: "triangle"
        case .addSubIssue: "arrow.turn.down.right"
        case .addRelation: "link.badge.plus"
        case .toggleSubscribe: "bell"
        case .copyIssueId: "number"
        case .copyLink: "link"
        case .duplicateIssue: "plus.square.on.square"
        case .deleteIssue: "trash"
        case .openHelp: "keyboard"
        default: "command"
        }
    }
}

/// The issue the palette acts on: its identifier and title, as the desktop's context pill.
private struct IssuePill: View {
    let id: String
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.issuePage(name: id)
        // A frame of the pill's height while the issue loads: an empty view is never put on
        // screen, and its loading would never start.
        Observed(model.state) { state in
            ZStack(alignment: .leading) {
                Color.clear.frame(width: 1, height: 24)
                if let issue = state.page?.issue {
                    pill(issue)
                }
            }
        }
        .askingAgain { model.shown() }
    }

    private func pill(_ issue: Issue) -> some View {
        HStack(spacing: 6) {
            Text(issue.identifier).font(.caption.monospaced()).foregroundStyle(.secondary)
            Text(issue.title).font(.caption).foregroundStyle(.primary).lineLimit(1)
        }
        .padding(.horizontal, 10)
        .frame(minHeight: 24)
        .background(Palette.control, in: Capsule())
        .accessibilityElement(children: .combine)
        .accessibilityLabel(SharedWords.shared.navActingOn(id: issue.identifier, title: issue.title))
    }
}

/// A key as a keycap: `⇧⌘C`, or `G I` for a sequence.
private struct KeyCaps: View {
    let label: String

    var body: some View {
        HStack(spacing: 3) {
            ForEach(Array(label.split(separator: " ").enumerated()), id: \.offset) { _, part in
                Text(part)
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 6)
                    .frame(minWidth: 20, minHeight: 20)
                    .background(Palette.control, in: RoundedRectangle(cornerRadius: 5))
            }
        }
        .accessibilityHidden(true)
    }
}
