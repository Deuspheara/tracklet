@preconcurrency import Shared
import SwiftUI

/// The places of the tab bar.
enum Place: String, CaseIterable {
    case inbox, myIssues, third, switcher, search
}

/// What only the switcher leads to, shown under the switcher's own button.
enum Behind: String {
    case projects, views, teams, favorites, triage, archive, cycles

    var title: String {
        switch self {
        case .projects: SharedWords.shared.navProjects
        case .views: SharedWords.shared.navViews
        case .teams: SharedWords.shared.navTeams
        case .favorites: SharedWords.shared.navFavorites
        case .triage: SharedWords.shared.navTriage
        case .archive: SharedWords.shared.navArchive
        case .cycles: SharedWords.shared.navCycles
        }
    }

    /// The list it is, when it is one of the switcher's lists.
    var section: BrowseSection? {
        switch self {
        case .projects: .projects
        case .views: .views
        case .teams: .teams
        case .favorites: .favorites
        case .triage, .archive, .cycles: nil
        }
    }
}

/// A place of the iPad's sidebar, the desktop app's: the inbox, one's issues, search, the
/// workspace's pages, each favorite and each team.
enum Spot: Hashable, Codable {
    case inbox, myIssues, search, projects, views, triage, archive, cycles
    case team(String)
    case favorite(Page)
}

extension EnvironmentValues {
    /// Where a screen stands on the iPad (`Pane` of the shared `layout/Panes.kt`): alone, as the
    /// list beside the detail, or as the detail.
    @Entry var pane: Pane = .single
    /// Drawn for the iPad's shell (`WideShell`): its glass bars and the desktop's dense rows. A
    /// phone's screens keep their own.
    @Entry var wide = false
    /// Runs a command of the shared registry on the screen in front, as its key does; false when
    /// nothing there answers it. Set by the keyboard's support (TRK-221); the command palette
    /// offers the issue's actions only when it is.
    @Entry var runCommand: ((Shared.Command) -> Bool)? = nil
}

/// A page open over a tab's first screen.
enum Page: Hashable, Codable {
    case issue(String)
    case project(String)
    case team(String)
    case view(String)
    case cycle(String)

    /// A list of issues, which stands in the list's place on the iPad; the others are details.
    var isList: Bool { shared.isList }

    init(_ target: Favorite) { self.init(kind: target.kind, id: target.id) }

    init(_ page: OpenPage) { self.init(kind: page.kind, id: page.id) }

    private init(kind: FavoriteKind?, id: String) {
        switch kind {
        case .issue?: self = .issue(id)
        case .project?: self = .project(id)
        case .team?: self = .team(id)
        case .view?: self = .view(id)
        case nil: self = .cycle(id)
        }
    }

    /// The page as the shared rules (`layout/Panes.kt`) know it.
    var shared: OpenPage {
        switch self {
        case .issue(let id): OpenPage(kind: .issue, id: id)
        case .project(let id): OpenPage(kind: .project, id: id)
        case .team(let id): OpenPage(kind: .team, id: id)
        case .view(let id): OpenPage(kind: .view, id: id)
        case .cycle(let id): OpenPage(kind: nil, id: id)
        }
    }
}

/// The shared rules of the pages open over one place (`layout/Panes.kt`), which Android's tab
/// stacks follow too, on the iPad's pages.
private enum Rules {
    static var panes: Shared.Panes { Shared.Panes.shared }

    static func opening(_ open: [Page], _ page: Page, _ pane: Pane) -> [Page] {
        panes.opening(open: open.map(\.shared), page: page.shared, pane: pane).map(Page.init)
    }

    static func closing(_ open: [Page], _ page: Page) -> [Page] {
        panes.closing(open: open.map(\.shared), page: page.shared).map(Page.init)
    }

    static func list(_ open: [Page]) -> Page? { panes.list(open: open.map(\.shared)).map(Page.init) }

    static func detail(_ open: [Page]) -> Page? { panes.detail(open: open.map(\.shared)).map(Page.init) }

    static func overDetail(_ open: [Page]) -> [Page] {
        panes.overDetail(open: open.map(\.shared)).map(Page.init)
    }
}

/// Where the app is: the tab in front, the pages open over each, and the sheets. The pages are
/// kept for when the system ends the app, and belong to one visit of one workspace.
@MainActor
@Observable
final class Router {
    private static let key = "navigation"

    private struct Kept: Codable {
        var visit: String
        var selected: String
        var behind: String
        var paths: [String: [Page]]
        // The iPad's (absent from what older builds kept).
        var spot: Spot?
        var pages: [Spot: [Page]]?
    }

    let visit: String
    var selected: Place { didSet { keep() } }
    var behind: Behind { didSet { keep() } }
    private var paths: [Place: [Page]] { didSet { keep() } }
    /// The iPad's sidebar (`WideShell`) instead of the phone's tab bar.
    let wide: Bool
    var spot: Spot { didSet { keep() } }
    /// The pages open over each place of the iPad: the lists first, then the details, by the shared
    /// rules (`layout/Panes.kt`). Only `open(_:from:)` adds to them, and it keeps that order.
    private var pages: [Spot: [Page]] {
        didSet {
            forgetClosed(oldValue)
            keep()
        }
    }
    /// The view models of the iPad's issue pages, kept while the page is open: turning the iPad or
    /// resizing its window makes the panes again, and what was being typed is in them.
    @ObservationIgnored private var owners: [String: ScreenOwner] = [:]
    var composing = false
    var switching = false
    var configuring = false
    /// The iPad's command palette (⌘K), over every pane.
    var paletteShown = false
    /// The iPad's sidebar opened or folded to its rail by hand; nil leaves it to the window's width.
    var sidebarOpen: Bool?

    init(visit: String, wide: Bool = false) {
        self.visit = visit
        self.wide = wide
        let kept = UserDefaults.standard.data(forKey: Self.key)
            .flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
            .flatMap { $0.visit == visit ? $0 : nil }
        selected = kept.flatMap { Place(rawValue: $0.selected) } ?? .myIssues
        behind = kept.flatMap { Behind(rawValue: $0.behind) } ?? .projects
        paths = Dictionary(uniqueKeysWithValues: (kept?.paths ?? [:]).compactMap { name, pages in
            Place(rawValue: name).map { ($0, pages) }
        })
        spot = kept?.spot ?? .myIssues
        pages = kept?.pages ?? [:]
    }

    /// Nothing of what was read stays after signing out.
    static func forget() {
        UserDefaults.standard.removeObject(forKey: key)
    }

    func path(of place: Place) -> Binding<[Page]> {
        Binding(
            get: { self.paths[place] ?? [] },
            set: { self.paths[place] = $0 }
        )
    }

    /// The owner of the view models of the issue `name`'s page on the iPad.
    func owner(ofIssue name: String) -> ScreenOwner {
        if let held = owners[name] { return held }
        let made = ScreenOwner()
        owners[name] = made
        return made
    }

    private func forgetClosed(_ before: [Spot: [Page]]) {
        let open = Set(pages.values.joined())
        for case .issue(let name) in before.values.joined() where !open.contains(.issue(name)) {
            owners[name] = nil
        }
    }

    /// Open a page over the tab in front.
    func open(_ page: Page) {
        var path = paths[selected] ?? []
        if path.last != page { path.append(page) }
        paths[selected] = path
    }

    func open(_ target: Favorite) { open(Page(target)) }

    /// Open a page from a screen standing in `pane`. On the iPad, an issue or a project chosen in
    /// the list takes the detail's place; anything else goes over what is shown.
    func open(_ page: Page, from pane: Pane) {
        guard wide else { return open(page) }
        pages[spot] = Rules.opening(pages[spot] ?? [], page, pane)
    }

    func open(_ target: Favorite, from pane: Pane) { open(Page(target), from: pane) }

    /// Close `page` and what was opened over it, as going back from it does.
    func close(_ page: Page) {
        guard wide, let open = pages[spot] else { return }
        pages[spot] = Rules.closing(open, page)
    }

    /// Everything open over `spot`, one stack, as shown when there is no room for two panes.
    func stack(of spot: Spot) -> Binding<[Page]> {
        Binding(
            get: { self.pages[spot] ?? [] },
            set: { self.pages[spot] = $0 }
        )
    }

    /// The list shown in the list's pane, when it is not the place's own.
    func list(of spot: Spot) -> Page? { Rules.list(pages[spot] ?? []) }

    /// Back from that list to the place's own.
    func closeList(of spot: Spot) {
        guard let last = list(of: spot) else { return }
        close(last)
    }

    /// The page in the detail's pane, and what was opened over it.
    func detail(of spot: Spot) -> Page? { Rules.detail(pages[spot] ?? []) }

    /// Back from the detail to a list that fills both panes.
    func closeDetail(of spot: Spot) {
        guard let page = detail(of: spot) else { return }
        close(page)
    }

    func overDetail(of spot: Spot) -> Binding<[Page]> {
        Binding(
            get: { Rules.overDetail(self.pages[spot] ?? []) },
            set: { over in
                let open = self.pages[spot] ?? []
                guard let first = open.firstIndex(where: { !$0.isList }) else { return }
                self.pages[spot] = Array(open[...first]) + over
            }
        )
    }

    func back() {
        paths[selected]?.removeLast()
    }

    func compose() {
        switching = false
        configuring = false
        paletteShown = false
        composing = true
    }

    /// What a link or the app itself asks to see opens on "My issues".
    func showPages() {
        switching = false
        composing = false
        configuring = false
        paletteShown = false
        selected = .myIssues
        spot = .myIssues
    }

    private func keep() {
        let kept = Kept(
            visit: visit,
            selected: selected.rawValue,
            behind: behind.rawValue,
            paths: Dictionary(uniqueKeysWithValues: paths.map { ($0.key.rawValue, $0.value) }),
            spot: spot,
            pages: pages
        )
        UserDefaults.standard.set(try? JSONEncoder().encode(kept), forKey: Self.key)
    }
}
