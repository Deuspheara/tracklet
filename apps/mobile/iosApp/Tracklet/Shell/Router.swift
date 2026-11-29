@preconcurrency import Shared
import SwiftUI

/// The places of the tab bar.
enum Place: String, CaseIterable {
    case inbox, myIssues, third, switcher, search
}

/// What only the switcher leads to, shown under the switcher's own button.
enum Behind: String {
    case projects, views, teams, favorites

    var title: String { rawValue.capitalized }

    var section: BrowseSection {
        switch self {
        case .projects: .projects
        case .views: .views
        case .teams: .teams
        case .favorites: .favorites
        }
    }
}

/// A page open over a tab's first screen.
enum Page: Hashable, Codable {
    case issue(String)
    case project(String)
    case team(String)
    case view(String)

    init(_ target: Favorite) {
        switch target.kind {
        case .issue: self = .issue(target.id)
        case .project: self = .project(target.id)
        case .team: self = .team(target.id)
        case .view: self = .view(target.id)
        }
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
    }

    let visit: String
    var selected: Place { didSet { keep() } }
    var behind: Behind { didSet { keep() } }
    private var paths: [Place: [Page]] { didSet { keep() } }
    var composing = false
    var switching = false
    var configuring = false

    init(visit: String) {
        self.visit = visit
        let kept = UserDefaults.standard.data(forKey: Self.key)
            .flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
            .flatMap { $0.visit == visit ? $0 : nil }
        selected = kept.flatMap { Place(rawValue: $0.selected) } ?? .myIssues
        behind = kept.flatMap { Behind(rawValue: $0.behind) } ?? .projects
        paths = Dictionary(uniqueKeysWithValues: (kept?.paths ?? [:]).compactMap { name, pages in
            Place(rawValue: name).map { ($0, pages) }
        })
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

    /// Open a page over the tab in front.
    func open(_ page: Page) {
        var path = paths[selected] ?? []
        if path.last != page { path.append(page) }
        paths[selected] = path
    }

    func open(_ target: Favorite) { open(Page(target)) }

    func back() {
        paths[selected]?.removeLast()
    }

    func compose() {
        switching = false
        configuring = false
        composing = true
    }

    /// What a link or the app itself asks to see opens on "My issues".
    func showPages() {
        switching = false
        composing = false
        configuring = false
        selected = .myIssues
    }

    private func keep() {
        let kept = Kept(
            visit: visit,
            selected: selected.rawValue,
            behind: behind.rawValue,
            paths: Dictionary(uniqueKeysWithValues: paths.map { ($0.key.rawValue, $0.value) })
        )
        UserDefaults.standard.set(try? JSONEncoder().encode(kept), forKey: Self.key)
    }
}
