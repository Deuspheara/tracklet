@preconcurrency import Shared
import SwiftUI

/// The iPad's sidebar, as in the TRK-228 prototype (style v2): a glass panel floating 8 pt from
/// the window's edges with 24 pt corners, the desktop's places in it
/// (`crates/desktop/src/screens/shell/sidebar.rs`), and a rail of their symbols when it is folded.
/// Its button folds and opens it; by itself it is open from the large width (1200 pt).
struct GlassSidebar: View {
    let open: Bool
    let unread: Int
    let waiting: Int
    let workspace: String
    let favorites: [BrowseRow]
    let teams: [BrowseRow]
    let refused: String?
    let toggle: () -> Void
    let switchTo: (WorkspaceRef) -> Void
    @Environment(Router.self) private var router

    /// The open sidebar's width, the prototype's, with the 8 pt it floats from the edge.
    static let openWidth: CGFloat = 262
    static let railWidth: CGFloat = 64

    var body: some View {
        VStack(alignment: open ? .leading : .center, spacing: 2) {
            topRow
            workspaceRow
            Spacer().frame(height: 6)
            ScrollView {
                VStack(alignment: open ? .leading : .center, spacing: 2) { places }
                    .padding(.bottom, 8)
            }
            .scrollIndicators(.hidden)
            footer
        }
        .padding(open ? 10 : 0)
        .padding(.vertical, open ? 0 : 10)
        .frame(width: open ? Self.openWidth : Self.railWidth)
        .frame(maxHeight: .infinity, alignment: .top)
        .glassRect(cornerRadius: 24)
        .overlay(alignment: .bottomLeading) {
            if let refused, open {
                Text(refused).font(.caption).foregroundStyle(Palette.danger).padding(12).padding(.bottom, 36)
            }
        }
    }

    private var topRow: some View {
        HStack {
            Button(open ? SharedWords.shared.navFoldSidebar : SharedWords.shared.navOpenSidebar, systemImage: "sidebar.left", action: toggle)
                .labelStyle(.iconOnly)
                .font(.system(size: 15))
                .foregroundStyle(.secondary)
                .frame(width: 36, height: 36)
                .contentShape(Circle())
                .buttonStyle(.plain)
            if open { Spacer(minLength: 0) }
        }
    }

    /// The workspace, which opens the switcher and the settings; search and New issue beside it.
    private var workspaceRow: some View {
        HStack(spacing: 8) {
            Menu {
                Observed(Services.shared.session.state) { state in
                    if case .signedIn(let here) = onEnum(of: state), here.workspaces.count > 1 {
                        Section {
                            ForEach(here.workspaces) { other in
                                Button { switchTo(other) } label: {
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
                    Text(initials)
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(.white)
                        .frame(width: 22, height: 22)
                        .background(Palette.accent, in: RoundedRectangle(cornerRadius: 6))
                    if open {
                        Text(name).font(.subheadline.weight(.semibold)).foregroundStyle(.primary).lineLimit(1)
                    }
                }
                .frame(minWidth: 36, minHeight: 36)
                .contentShape(Rectangle())
            }
            .accessibilityLabel(SharedWords.shared.navSwitchWorkspaceIn(name: name))
            if open {
                Spacer(minLength: 0)
                Button(SharedWords.shared.menuPalette, systemImage: "magnifyingglass") { router.paletteShown = true }
                    .labelStyle(.iconOnly)
                    .font(.system(size: 15))
                    .foregroundStyle(.secondary)
                    .frame(width: 32, height: 32)
                    .contentShape(Circle())
                    .buttonStyle(.plain)
                Button(SharedWords.shared.navNewIssue, systemImage: "square.and.pencil") { router.compose() }
                    .labelStyle(.iconOnly)
                    .font(.system(size: 14))
                    .foregroundStyle(.primary)
                    .frame(width: 32, height: 32)
                    .background(Palette.control, in: Circle())
                    .contentShape(Circle())
                    .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, open ? 6 : 0)
    }

    @ViewBuilder
    private var places: some View {
        place(.inbox, SharedWords.shared.navInbox, "tray", count: unread)
        place(.myIssues, SharedWords.shared.navMyIssues, "dot.viewfinder")
        if !open {
            place(.search, SharedWords.shared.navSearch, "magnifyingglass")
        }
        heading(SharedWords.shared.navWorkspace)
        place(.projects, SharedWords.shared.navProjects, "cube")
        place(.views, SharedWords.shared.navViews, "square.stack.3d.up")
        place(.cycles, SharedWords.shared.navCycles, "arrow.triangle.2.circlepath")
        place(.triage, SharedWords.shared.navTriage, "tray.and.arrow.down")
        place(.archive, SharedWords.shared.navArchive, "archivebox")
        if !favorites.isEmpty {
            heading(SharedWords.shared.navFavorites)
            ForEach(favorites, id: \.self) { row in
                let page = Page(row.target)
                if row.target.kind == .project {
                    self.row(.favorite(page), name: row.target.name) {
                        ProjectMark(icon: row.icon, color: row.color, size: 18)
                    }
                } else {
                    place(.favorite(page), row.target.name, symbol(of: row.target.kind), color: row.color)
                }
            }
        }
        if !teams.isEmpty {
            heading(SharedWords.shared.navYourTeams)
            ForEach(teams, id: \.self) { row in
                team(row)
            }
        }
        if open {
            place(.search, SharedWords.shared.navSearch, "magnifyingglass")
        }
    }

    /// A section's name; a short line between groups in the rail.
    @ViewBuilder
    private func heading(_ name: String) -> some View {
        if open {
            Text(name)
                .font(.caption.weight(.medium))
                .foregroundStyle(Palette.textTertiary)
                .padding(.horizontal, 12)
                .padding(.top, 14)
                .padding(.bottom, 4)
                .accessibilityAddTraits(.isHeader)
        } else {
            Capsule().fill(Palette.borderPanel).frame(width: 24, height: 1).padding(.vertical, 8)
                .accessibilityHidden(true)
        }
    }

    private func place(
        _ spot: Spot,
        _ name: String,
        _ symbol: String,
        count: Int = 0,
        color: String = ""
    ) -> some View {
        row(spot, name: name, count: count) {
            Image(systemName: symbol)
                .font(.system(size: 16))
                .foregroundStyle(color.isEmpty ? Color.secondary : Color(server: color))
        }
    }

    private func team(_ row: BrowseRow) -> some View {
        self.row(.team(row.target.id), name: row.target.name) {
            Text(String(row.target.name.prefix(1)).uppercased())
                .font(.system(size: 10, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 18, height: 18)
                .background(
                    row.color.isEmpty ? Palette.textTertiary : Color(server: row.color),
                    in: RoundedRectangle(cornerRadius: 5)
                )
        }
    }

    private func row(
        _ spot: Spot,
        name: String,
        count: Int = 0,
        @ViewBuilder icon: () -> some View
    ) -> some View {
        let on = router.spot == spot
        return Button { router.spot = spot } label: {
            HStack(spacing: 10) {
                icon().frame(width: 20)
                if open {
                    Text(name).font(.subheadline).lineLimit(1)
                        .foregroundStyle(on ? Color.primary : Palette.navText)
                    Spacer(minLength: 0)
                    if count > 0 {
                        Text("\(count)").font(.caption.monospacedDigit()).foregroundStyle(Palette.textTertiary)
                    }
                }
            }
            .padding(.horizontal, open ? 12 : 0)
            .frame(maxWidth: open ? .infinity : 44, minHeight: open ? 36 : 44)
            .frame(width: open ? nil : 44)
            .background {
                if on {
                    Capsule().fill(Palette.sidebarActive)
                }
            }
            .overlay(alignment: .topTrailing) {
                if !open && count > 0 {
                    Text(count > 99 ? "99+" : "\(count)")
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .frame(minWidth: 16, minHeight: 16)
                        .background(Palette.accent, in: Capsule())
                        .offset(x: 2, y: -2)
                }
            }
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityValue(count > 0 ? "\(count)" : "")
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// Whether every change made here has reached the server.
    private var footer: some View {
        HStack(spacing: 6) {
            Circle().fill(waiting == 0 ? Palette.ok : Palette.warn).frame(width: 6, height: 6)
            if open {
                Text(waiting == 0 ? SharedWords.shared.navSynced : SharedWords.shared.navToSend(count: Int32(waiting)))
                    .font(.caption)
                    .foregroundStyle(Palette.textTertiary)
            }
        }
        .padding(.horizontal, open ? 12 : 0)
        .frame(minHeight: 28)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(waiting == 0 ? SharedWords.shared.navSynced : SharedWords.shared.navToSend(count: Int32(waiting)))
    }

    private var name: String { workspace.isEmpty ? "Tracklet" : workspace }

    private var initials: String {
        let words = name.split(separator: " ").prefix(2)
        return words.map { String($0.prefix(1)) }.joined().uppercased()
    }
}
