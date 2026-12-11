@preconcurrency import Shared
import SwiftUI
import UserNotifications

/// The iPad's shell, as in the TRK-228 prototype (style v2): the desktop app's places
/// (`crates/desktop/src/screens/shell/sidebar.rs`) in a floating glass sidebar (`GlassSidebar`),
/// open from the large width and a rail of symbols under it; each place shows its list and, where
/// there is room, what was chosen in it beside it (`PlacePanes`), under glass bars; the command palette
/// and the toasts float over them. A compact window (a narrow Split View) has the system's tab bar
/// and one stack instead. The phone keeps `MainTabs`.
struct WideShell: View {
    @State private var router: Router
    @State private var unread = 0
    @State private var messages = Messages()
    @State private var composer = ScreenOwner()
    @State private var owner = ScreenOwner()
    @State private var favorites: [BrowseRow] = []
    @State private var teams: [BrowseRow] = []
    @State private var workspace = ""
    @State private var refused: String?
    @State private var waiting = 0
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(Keyboard.self) private var keyboard

    init(visit: String) {
        _router = State(initialValue: Router(visit: visit, wide: true))
    }

    var body: some View {
        GeometryReader { window in
            if sizeClass == .compact {
                tabs
            } else {
                glass(width: window.size.width)
            }
        }
        .environment(router)
        .focusedSceneValue(\.router, router)
        // The palette's issue actions run as their keys do, through the screen in front.
        .environment(\.runCommand) { keyboard.run($0) }
        .sheet(isPresented: $router.configuring) {
            SettingsScreen().environment(router).tint(Palette.accent)
        }
        .sheet(isPresented: $router.composing) {
            NewIssueScreen(owner: composer).environment(router).tint(Palette.accent)
        }
        .onAppear(perform: restrictSize)
        // The same duties as the phone's tabs (`MainTabs`).
        .task { await messages.listenForRefusals() }
        .task { await messages.listenForAnnouncements() }
        .task { await messages.listenForAnswers() }
        .task {
            for await inbox in Services.shared.inbox.inbox {
                unread = Int(inbox?.unread ?? 0)
            }
        }
        .task {
            for await count in Services.shared.sync.waiting {
                waiting = count.intValue
            }
        }
        .task {
            for await directory in Services.shared.directory.directory {
                workspace = directory?.workspaceName ?? ""
            }
        }
        .task { await follow(.favorites) { favorites = $0 } }
        .task { await follow(.teams) { teams = $0 } }
        .task { await followLinks() }
        .task {
            for await _ in Services.shared.links.pages {
                router.showPages()
            }
        }
        .task {
            for await calling in Services.shared.shares.calling where calling.boolValue {
                router.compose()
                Services.shared.shares.answered()
            }
        }
        .onChange(of: unread) { _, count in
            UNUserNotificationCenter.current().setBadgeCount(count)
        }
    }

    /// The glass sidebar, the place in front, and what floats over them.
    private func glass(width: CGFloat) -> some View {
        let open = router.sidebarOpen ?? (width >= LayoutTokens.large)
        let toggle = { withAnimation(.snappy) { router.sidebarOpen = !open } }
        return ZStack {
            HStack(spacing: 0) {
                GlassSidebar(
                    open: open,
                    unread: unread,
                    waiting: waiting,
                    workspace: workspace,
                    favorites: favorites,
                    teams: teams,
                    refused: refused,
                    toggle: toggle,
                    switchTo: switchTo
                )
                .padding(.leading, 8)
                .padding(.vertical, 8)
                place(router.spot)
            }
            if router.paletteShown {
                CommandPalette(sidebarOpen: open, toggleSidebar: toggle)
                    .transition(.opacity)
            }
        }
        .animation(.snappy(duration: 0.2), value: router.paletteShown)
        .background { backdrop }
        .overlay(alignment: .bottomTrailing) { ToastView(messages: messages, wide: true) }
        .environment(\.wide, true)
        // Turning the iPad, or resizing its window across the large width, leaves the sidebar to it.
        .onChange(of: width >= LayoutTokens.large) { router.sidebarOpen = nil }
    }

    /// The canvas, lit from the corner the sidebar stands in, for its glass to show.
    private var backdrop: some View {
        ZStack {
            Palette.canvas
            RadialGradient(
                colors: [Palette.accent.opacity(0.14), .clear],
                center: .topLeading,
                startRadius: 0,
                endRadius: 900
            )
        }
        .ignoresSafeArea()
    }

    @ViewBuilder
    private func place(_ spot: Spot) -> some View {
        switch spot {
        case .inbox: PlacePanes(spot: .inbox, empty: SharedWords.shared.navNoNotification) { InboxScreen() }
        case .myIssues: PlacePanes(spot: .myIssues, empty: SharedWords.shared.navNoIssue) { MyIssuesScreen() }
        case .search: PlacePanes(spot: .search, empty: SharedWords.shared.navNothing) { SearchScreen() }
        case .projects: PlacePanes(spot: .projects, empty: SharedWords.shared.navNoProject) { BrowseScreen(section: .projects) }
        case .views: PlacePanes(spot: .views, empty: SharedWords.shared.navNoIssue) { BrowseScreen(section: .views) }
        case .triage: PlacePanes(spot: .triage, empty: SharedWords.shared.navNoIssue) { TriageScreen() }
        case .archive: PlacePanes(spot: .archive, splits: false, empty: "") { ArchiveScreen() }
        case .cycles: PlacePanes(spot: .cycles, empty: SharedWords.shared.navNoCycle) { CyclesScreen() }
        case .favorite(let page): favorite(page).id(spot)
        case .team(let id):
            PlacePanes(spot: .team(id), empty: SharedWords.shared.navNoIssue) { IssueListScreen(subject: .team(id)).id(id) }
                .id(spot)
        }
    }

    /// A compact window's: the system's tab bar, its sidebar when there is room for one.
    private var tabs: some View {
        TabView(selection: $router.spot) {
            Tab(SharedWords.shared.navInbox, systemImage: "tray", value: Spot.inbox) {
                PlacePanes(spot: .inbox, empty: SharedWords.shared.navNoNotification) { InboxScreen() }
            }
            .badge(unread)
            Tab(SharedWords.shared.navMyIssues, systemImage: "dot.viewfinder", value: Spot.myIssues) {
                PlacePanes(spot: .myIssues, empty: SharedWords.shared.navNoIssue) { MyIssuesScreen() }
            }
            Tab(value: Spot.search, role: .search) {
                PlacePanes(spot: .search, empty: SharedWords.shared.navNothing) { SearchScreen() }
            }
            TabSection(SharedWords.shared.navWorkspace) {
                Tab(SharedWords.shared.navProjects, systemImage: "cube", value: Spot.projects) {
                    PlacePanes(spot: .projects, empty: SharedWords.shared.navNoProject) { BrowseScreen(section: .projects) }
                }
                Tab(SharedWords.shared.navViews, systemImage: "square.stack.3d.up", value: Spot.views) {
                    PlacePanes(spot: .views, empty: SharedWords.shared.navNoIssue) { BrowseScreen(section: .views) }
                }
                Tab(SharedWords.shared.navCycles, systemImage: "arrow.triangle.2.circlepath", value: Spot.cycles) {
                    PlacePanes(spot: .cycles, empty: SharedWords.shared.navNoCycle) { CyclesScreen() }
                }
                Tab(SharedWords.shared.navTriage, systemImage: "tray.and.arrow.down", value: Spot.triage) {
                    PlacePanes(spot: .triage, empty: SharedWords.shared.navNoIssue) { TriageScreen() }
                }
                Tab(SharedWords.shared.navArchive, systemImage: "archivebox", value: Spot.archive) {
                    PlacePanes(spot: .archive, splits: false, empty: "") { ArchiveScreen() }
                }
            }
            if !favorites.isEmpty {
                TabSection(SharedWords.shared.navFavorites) {
                    ForEach(favorites, id: \.self) { row in
                        let page = Page(row.target)
                        Tab(value: Spot.favorite(page)) {
                            favorite(page)
                        } label: {
                            Label {
                                Text(row.target.name)
                            } icon: {
                                Image(uiImage: favoriteMark(row))
                            }
                        }
                    }
                }
            }
            if !teams.isEmpty {
                TabSection(SharedWords.shared.navYourTeams) {
                    ForEach(teams, id: \.self) { row in
                        let id = row.target.id
                        Tab(value: Spot.team(id)) {
                            PlacePanes(spot: .team(id), empty: SharedWords.shared.navNoIssue) {
                                IssueListScreen(subject: .team(id)).id(id)
                            }
                        } label: {
                            Label {
                                Text(row.target.name)
                            } icon: {
                                Image(uiImage: initial(of: row.target.name, color: row.color))
                            }
                        }
                    }
                }
            }
        }
        .tabViewStyle(.sidebarAdaptable)
        .tabViewSidebarHeader { header }
        .tint(.primary)
        .overlay(alignment: .bottom) { ToastView(messages: messages) }
    }

    /// The desktop's sidebar header: the workspace, which opens the switcher, and New issue.
    private var header: some View {
        HStack(spacing: 8) {
            Menu {
                Observed(Services.shared.session.state) { state in
                    if case .signedIn(let here) = onEnum(of: state), here.workspaces.count > 1 {
                        Section {
                            ForEach(here.workspaces) { other in
                                Button {
                                    switchTo(other)
                                } label: {
                                    if other.id == here.workspace.id {
                                        Label(other.name, systemImage: "checkmark")
                                    } else {
                                        Text(other.name)
                                    }
                                }
                            }
                        }
                    }
                }
                Button(SharedWords.shared.navSettings, systemImage: "gearshape") { router.configuring = true }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "checkmark")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.white)
                        .frame(width: 22, height: 22)
                        .background(Palette.accent, in: RoundedRectangle(cornerRadius: 6))
                    Text(workspace.isEmpty ? "Tracklet" : workspace)
                        .font(.headline)
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Image(systemName: "chevron.down").font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(SharedWords.shared.navSwitchWorkspaceIn(name: workspace.isEmpty ? "Tracklet" : workspace))
            Spacer(minLength: 0)
            Button(SharedWords.shared.navNewIssue, systemImage: "square.and.pencil") { router.compose() }
                .labelStyle(.iconOnly)
                .frame(minWidth: 44, minHeight: 44)
        }
        .overlay(alignment: .bottomLeading) {
            if let refused { Text(refused).font(.caption).foregroundStyle(Palette.danger).offset(y: 18) }
        }
    }

    /// A favorite opens on its own: an issue alone, a list or a project with its details beside.
    @ViewBuilder
    private func favorite(_ page: Page) -> some View {
        let spot = Spot.favorite(page)
        switch page {
        case .issue(let id): PlacePanes(spot: spot, splits: false, empty: "") { IssuePageScreen(name: id).id(id) }
        case .project(let id): PlacePanes(spot: spot, empty: SharedWords.shared.navNoIssue) { ProjectScreen(id: id).id(id) }
        case .team(let id): PlacePanes(spot: spot, empty: SharedWords.shared.navNoIssue) { IssueListScreen(subject: .team(id)).id(id) }
        case .view(let id): PlacePanes(spot: spot, empty: SharedWords.shared.navNoIssue) { IssueListScreen(subject: .view(id)).id(id) }
        // A cycle cannot be a favorite.
        case .cycle(let id): PlacePanes(spot: spot, splits: false, empty: "") { CycleScreen(id: id).id(id) }
        }
    }

    /// The rows of the favorites or of the teams, as the switcher's lists have them. A place that
    /// is gone (unstarred, left) gives way to My issues.
    private func follow(_ section: BrowseSection, _ show: @escaping ([BrowseRow]) -> Void) async {
        let model = owner.models.browse(section: section)
        model.shown()
        for await state in model.state where !state.loading {
            let rows = state.groups.flatMap(\.rows)
            show(rows)
            let gone: Bool = switch router.spot {
            case .favorite(let page) where section == .favorites: !rows.contains { Page($0.target) == page }
            case .team(let id) where section == .teams: !rows.contains { $0.target.id == id }
            default: false
            }
            if gone && state.failure == nil { router.spot = .myIssues }
        }
    }

    /// The smallest window the screens are drawn for: an iPhone's width, and the height under
    /// which a laptop's landscape window counts as short.
    private func restrictSize() {
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            scene.sizeRestrictions?.minimumSize = CGSize(width: 375, height: LayoutTokens.mediumHeight)
        }
    }

    private func switchTo(_ other: WorkspaceRef) {
        let session = Services.shared.session
        Task { @MainActor in
            do {
                try await session.switchTo(workspace: other.id)
                refused = nil
            } catch {
                refused = SharedWords.shared.navNotOpened(name: other.name)
            }
        }
    }

    /// Opens what a link names, in its workspace (as `MainTabs.followLinks`).
    private func followLinks() async {
        for await link in Services.shared.links.link {
            guard let link, case .page(let page) = onEnum(of: link) else { continue }
            let asked: any AppLinkPage = switch onEnum(of: page) {
            case .issue(let issue): issue
            case .project(let project): project
            }
            guard let target = try? await ShellKt.pageAskedBy(link: asked, session: Services.shared.session)
            else { continue }
            router.showPages()
            router.open(target, from: .list)
            Services.shared.links.done(link: link)
        }
    }

    /// A symbol in a colour of the server's, kept in it: the sidebar tints its icons otherwise.
    /// A favorite's mark: a project's own icon on its colour, the place's symbol for the others.
    @MainActor
    private func favoriteMark(_ row: BrowseRow) -> UIImage {
        guard row.target.kind == .project else { return mark(symbol(of: row.target.kind), color: row.color) }
        let renderer = ImageRenderer(content: ProjectMark(icon: row.icon, color: row.color, size: 20))
        renderer.scale = UIScreen.main.scale
        return renderer.uiImage?.withRenderingMode(.alwaysOriginal) ?? UIImage()
    }

    private func mark(_ symbol: String, color: String) -> UIImage {
        let size = UIImage.SymbolConfiguration(pointSize: 15, weight: .regular)
        guard let drawn = UIImage(systemName: symbol, withConfiguration: size) else { return UIImage() }
        if color.isEmpty { return drawn.withRenderingMode(.alwaysTemplate) }
        return drawn.withTintColor(UIColor(Color(server: color)), renderingMode: .alwaysOriginal)
    }

    /// The desktop's team badge: the team's initial in its colour.
    private func initial(of name: String, color: String) -> UIImage {
        let letter = String(name.first ?? "T").uppercased() as NSString
        let ink = color.isEmpty ? UIColor.secondaryLabel : UIColor(Color(server: color))
        let font = UIFont.systemFont(ofSize: 15, weight: .semibold)
        let words: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: ink]
        let side: CGFloat = 20
        let measured = letter.size(withAttributes: words)
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { _ in
            letter.draw(
                at: CGPoint(x: (side - measured.width) / 2, y: (side - measured.height) / 2),
                withAttributes: words
            )
        }
        .withRenderingMode(.alwaysOriginal)
    }
}

/// A place's list and what was chosen in it: side by side from the expanded width, one stack
/// under it. On the iPad's glass shell the bars of both float over them (`WideBars.swift`). Both read the same pages (`Router.stack(of:)`), so a window that is resized keeps
/// what it shows.
struct PlacePanes<Root: View>: View {
    let spot: Spot
    var splits = true
    /// What the detail's pane says while nothing is chosen.
    let empty: String
    @ViewBuilder let root: () -> Root
    @Environment(Router.self) private var router
    /// Whether the list shows a board, which takes the whole width; an issue chosen on it
    /// covers it until Back.
    @State private var board = false

    var body: some View {
        GeometryReader { space in
            if splits && space.size.width >= LayoutTokens.expanded {
                split(width: space.size.width)
            } else {
                single
            }
        }
    }

    private var single: some View {
        NavigationStack(path: router.stack(of: spot)) {
            root().navigationDestination(for: Page.self) { PageScreen(page: $0) }
        }
        .environment(\.pane, .single)
    }

    /// The list at the desktop's inbox width, and the detail filling the rest. Two stacks side by
    /// side rather than a `NavigationSplitView`: inside the sidebar's own split view, its list
    /// column did not keep its width.
    private func split(width: CGFloat) -> some View {
        let covered = board && router.detail(of: spot) != nil
        // The desktop's inbox width, narrower in a narrower window (the TRK-228 prototype).
        let listWidth = width >= 1000 ? LayoutTokens.listWidth : 340
        return HStack(spacing: 0) {
            NavigationStack { list }
                .frame(width: board ? width : listWidth)
                .environment(\.pane, .list)
                .environment(\.reportBoard) { board = $0 }
                .accessibilityHidden(covered)
            if !board {
                Divider().ignoresSafeArea()
                detail
            }
        }
        .overlay {
            if covered { detail.background(Palette.canvas) }
        }
    }

    private var detail: some View {
        NavigationStack(path: router.overDetail(of: spot)) {
            Group {
                if let page = router.detail(of: spot) {
                    PageScreen(page: page)
                        .toolbar {
                            if board {
                                ToolbarItem(placement: .topBarLeading) {
                                    Button(SharedWords.shared.boardBack, systemImage: "chevron.backward") {
                                        router.closeDetail(of: spot)
                                    }
                                }
                            }
                        }
                } else {
                    QuietScreen(title: empty).background(Palette.canvas)
                }
            }
            .navigationDestination(for: Page.self) { PageScreen(page: $0) }
        }
        .environment(\.pane, .detail)
    }

    /// The place's own list, or the one opened from it (a view chosen among the views).
    @ViewBuilder
    private var list: some View {
        if let page = router.list(of: spot) {
            PageScreen(page: page)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button(SharedWords.shared.navBack, systemImage: "chevron.backward") { router.closeList(of: spot) }
                    }
                }
        } else {
            root()
        }
    }
}

extension EnvironmentValues {
    /// How a list of issues tells the panes around it that it shows a board.
    @Entry var reportBoard: ((Bool) -> Void)? = nil
}

/// The screen of a page.
struct PageScreen: View {
    let page: Page

    var body: some View {
        switch page {
        case .issue(let id): IssuePageScreen(name: id).id(id)
        case .project(let id): ProjectScreen(id: id).id(id)
        case .team(let id): IssueListScreen(subject: .team(id)).id(id)
        case .view(let id): IssueListScreen(subject: .view(id)).id(id)
        case .cycle(let id): CycleScreen(id: id).id(id)
        }
    }
}
