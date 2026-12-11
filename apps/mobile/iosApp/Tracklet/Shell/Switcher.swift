@preconcurrency import Shared
import SwiftUI

/// A place the switcher's menu leads to.
enum Destination: Equatable {
    case inbox, myIssues, behind(Behind), none
}

/// What the switcher button opens: the workspace, the way to the settings and the places.
struct SwitcherSheet: View {
    let current: Destination
    let onChoose: (Destination) -> Void
    let onSettings: () -> Void
    @State private var name = ""
    @State private var refused: String?

    var body: some View {
        NavigationStack {
            Observed(Services.shared.session.state) { state in
                List {
                    if case .signedIn(let here) = onEnum(of: state), here.workspaces.count > 1 {
                        Section {
                            ForEach(here.workspaces) { workspace in
                                ChoiceRow(title: workspace.name, selected: workspace.id == here.workspace.id) {
                                    switchTo(workspace)
                                } leading: {
                                    Image(systemName: "building.2")
                                }
                            }
                            if let refused {
                                Text(refused).font(.subheadline).foregroundStyle(Palette.danger)
                            }
                        }
                    }
                    Section {
                        place(SharedWords.shared.navInbox, "tray", .inbox)
                        place(SharedWords.shared.navMyIssues, "dot.viewfinder", .myIssues)
                        place(SharedWords.shared.navFavorites, "star", .behind(.favorites))
                        place(SharedWords.shared.navProjects, "cube", .behind(.projects))
                        place(SharedWords.shared.navViews, "square.stack.3d.up", .behind(.views))
                        place(SharedWords.shared.navCycles, "arrow.triangle.2.circlepath", .behind(.cycles))
                        place(SharedWords.shared.navTeams, "person.2", .behind(.teams))
                        place(SharedWords.shared.navTriage, "tray.and.arrow.down", .behind(.triage))
                        place(SharedWords.shared.navArchive, "archivebox", .behind(.archive))
                    }
                }
            }
            .navigationTitle(name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(SharedWords.shared.navSettings, systemImage: "gearshape", action: onSettings).tint(.primary)
                }
            }
        }
        .task {
            for await directory in Services.shared.directory.directory {
                name = directory?.workspaceName ?? ""
            }
        }
    }

    private func place(_ title: String, _ symbol: String, _ destination: Destination) -> some View {
        ChoiceRow(title: title, selected: current == destination) {
            onChoose(destination)
        } leading: {
            Image(systemName: symbol)
        }
        .foregroundStyle(.primary)
    }

    private func switchTo(_ workspace: WorkspaceRef) {
        let session = Services.shared.session
        // Not tied to the menu: the screens, and it, start over once there.
        Task { @MainActor in
            do {
                try await session.switchTo(workspace: workspace.id)
                refused = nil
            } catch {
                refused = SharedWords.shared.navNotOpened(name: workspace.name)
            }
        }
    }
}
