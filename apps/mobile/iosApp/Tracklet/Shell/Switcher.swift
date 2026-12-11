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
                        place("Inbox", "tray", .inbox)
                        place("My issues", "dot.viewfinder", .myIssues)
                        place("Favorites", "star", .behind(.favorites))
                        place("Projects", "cube", .behind(.projects))
                        place("Views", "square.stack.3d.up", .behind(.views))
                        place("Teams", "person.2", .behind(.teams))
                        place("Triage", "tray.and.arrow.down", .behind(.triage))
                        place("Archive", "archivebox", .behind(.archive))
                    }
                }
            }
            .navigationTitle(name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Settings", systemImage: "gearshape", action: onSettings).tint(.primary)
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
                refused = "\(workspace.name) could not be opened."
            }
        }
    }
}
