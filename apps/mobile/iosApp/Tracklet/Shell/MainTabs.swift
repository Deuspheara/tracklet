@preconcurrency import Shared
import SwiftUI
import UserNotifications

/// The system tab bar: three places, the switcher, and search on its own.
/// The third place is the favorites, or the project pinned there; what only the switcher leads to
/// is shown under the switcher's own button. Each tab has its own stack of pages.
struct MainTabs: View {
    @State private var router: Router
    @State private var pinned: String?
    @State private var unread = 0
    @State private var messages = Messages()
    /// The switcher asked for the settings, which open once it has closed.
    @State private var wantsSettings = false
    /// Kept so that closing the sheet does not lose what was typed.
    @State private var composer = ScreenOwner()

    init(visit: String) {
        _router = State(initialValue: Router(visit: visit))
    }

    var body: some View {
        TabView(selection: selection) {
            Tab(value: Place.inbox) {
                stack(.inbox) { InboxScreen() }
            } label: {
                SwiftUI.Label(SharedWords.shared.navInbox, systemImage: "tray.fill").labelStyle(.iconOnly)
            }
            .badge(unread)
            Tab(value: Place.myIssues) {
                stack(.myIssues) { MyIssuesScreen() }
            } label: {
                SwiftUI.Label(SharedWords.shared.navMyIssues, systemImage: "dot.viewfinder").labelStyle(.iconOnly)
            }
            Tab(value: Place.third) {
                // A screen of its own for each, so that pinning swaps what is shown.
                stack(.third) {
                    if let pinned {
                        ProjectScreen(id: pinned).id(pinned)
                    } else {
                        BrowseScreen(section: .favorites)
                    }
                }
            } label: {
                outlined(pinned == nil ? "star" : "cube", pinned == nil ? SharedWords.shared.navFavorites : SharedWords.shared.navPinned)
            }
            Tab(value: Place.switcher) {
                stack(.switcher) {
                    if let section = router.behind.section {
                        BrowseScreen(section: section).id(router.behind)
                    } else if router.behind == .triage {
                        TriageScreen()
                    } else if router.behind == .cycles {
                        CyclesScreen()
                    } else {
                        ArchiveScreen()
                    }
                }
            } label: {
                if router.selected == .switcher {
                    outlined(symbol(of: router.behind), SharedWords.shared.navSwitchViewIn(name: router.behind.title))
                } else {
                    outlined("chevron.up.chevron.down", SharedWords.shared.navSwitchView)
                }
            }
            Tab(value: Place.search, role: detachedRole) {
                stack(.search) { SearchScreen() }
            } label: {
                outlined("magnifyingglass", SharedWords.shared.navSearch)
            }
        }
        .tint(.primary)
        .overlay(alignment: .bottom) { ToastView(messages: messages) }
        .environment(router)
        // The menu bar's way to the places of this window.
        .focusedSceneValue(\.router, router)
        .sheet(isPresented: $router.configuring) {
            SettingsScreen().environment(router).tint(Palette.accent)
        }
        .sheet(isPresented: $router.composing) {
            NewIssueScreen(owner: composer).environment(router).tint(Palette.accent)
        }
        .sheet(isPresented: $router.switching, onDismiss: openWanted) {
            SwitcherSheet(current: current, onChoose: show, onSettings: {
                wantsSettings = true
                router.switching = false
            })
            .presentationDetents([.medium, .large])
            .presentationDragIndicator(.visible)
            .tint(Palette.accent)
        }
        .task { await messages.listenForRefusals() }
        .task { await messages.listenForAnnouncements() }
        .task { await messages.listenForAnswers() }
        .task {
            for await project in Services.shared.browse.pinned {
                pinned = project
            }
        }
        .task {
            for await inbox in Services.shared.inbox.inbox {
                unread = Int(inbox?.unread ?? 0)
            }
        }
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
        // The app's own icon counts what the inbox counts.
        .onChange(of: unread) { _, count in
            UNUserNotificationCenter.current().setBadgeCount(count)
        }
    }

    private func stack(_ place: Place, @ViewBuilder root: () -> some View) -> some View {
        NavigationStack(path: router.path(of: place)) {
            root()
                .navigationDestination(for: Page.self) { page in
                    switch page {
                    case .issue(let id): IssuePageScreen(name: id).id(id)
                    case .project(let id): ProjectScreen(id: id).id(id)
                    case .team(let id): IssueListScreen(subject: .team(id)).id(id)
                    case .view(let id): IssueListScreen(subject: .view(id)).id(id)
                    case .cycle(let id): CycleScreen(id: id).id(id)
                    }
                }
        }
        .tint(.primary)
    }

    /// The role the system draws in its own circle beside the bar.
    private var detachedRole: TabRole {
        if #available(iOS 27.0, *) {
            .prominent
        } else {
            .search
        }
    }

    /// Icons only, drawn as named. The bar swaps a symbol for its filled form, and our star
    /// is outlined, so the bar is given a picture of the symbol instead of the symbol.
    private func outlined(_ symbol: String, _ name: String) -> some View {
        Image(uiImage: picture(of: symbol))
            .accessibilityLabel(name)
    }

    private func picture(of symbol: String) -> UIImage {
        let size = UIImage.SymbolConfiguration(pointSize: 19, weight: .medium)
        guard let drawn = UIImage(systemName: symbol, withConfiguration: size) else {
            return UIImage()
        }
        return UIGraphicsImageRenderer(size: drawn.size)
            .image { _ in drawn.draw(at: .zero) }
            .withRenderingMode(.alwaysTemplate)
    }

    /// The switcher's button opens its menu over the current tab instead of leaving it; the tab
    /// in front pressed again goes back to its first screen.
    private var selection: Binding<Place> {
        Binding(
            get: { router.selected },
            set: { chosen in
                if chosen == .switcher {
                    router.switching = true
                } else if chosen == router.selected {
                    router.path(of: chosen).wrappedValue = []
                } else {
                    router.selected = chosen
                }
            }
        )
    }

    private var current: Destination {
        switch router.selected {
        case .inbox: .inbox
        case .myIssues: .myIssues
        case .third: pinned == nil ? .behind(.favorites) : .none
        case .switcher: .behind(router.behind)
        case .search: .none
        }
    }

    /// Goes where the switcher's menu said.
    private func show(_ destination: Destination) {
        switch destination {
        case .inbox: router.selected = .inbox
        case .myIssues: router.selected = .myIssues
        case .behind(.favorites) where pinned == nil: router.selected = .third
        case .behind(let behind):
            router.behind = behind
            router.path(of: .switcher).wrappedValue = []
            router.selected = .switcher
        case .none: break
        }
        router.switching = false
    }

    private func openWanted() {
        guard wantsSettings else { return }
        wantsSettings = false
        router.configuring = true
    }

    private func symbol(of behind: Behind) -> String {
        switch behind {
        case .views: "square.stack.3d.up"
        case .teams: "person.2"
        case .favorites: "star"
        case .projects: "cube"
        case .triage: "tray.and.arrow.down"
        case .archive: "archivebox"
        case .cycles: "arrow.triangle.2.circlepath"
        }
    }

    /// Opens what a link names, in its workspace.
    private func followLinks() async {
        for await link in Services.shared.links.link {
            guard let link, case .page(let page) = onEnum(of: link) else { continue }
            let asked: any AppLinkPage = switch onEnum(of: page) {
            case .issue(let issue): issue
            case .project(let project): project
            }
            // Nil when it was in another workspace: these screens go, and the new ones find it.
            guard let target = try? await ShellKt.pageAskedBy(link: asked, session: Services.shared.session)
            else { continue }
            router.showPages()
            router.open(target)
            Services.shared.links.done(link: link)
        }
    }
}
