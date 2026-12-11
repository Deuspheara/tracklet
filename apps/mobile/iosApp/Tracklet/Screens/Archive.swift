@preconcurrency import Shared
import SwiftUI

extension PutAwayIssue: @retroactive Identifiable {}
extension PutAway: @retroactive Identifiable {}

/// What a team deleted or archived, with a way to bring an issue back.
struct ArchiveScreen: View {
    @State private var owner = ScreenOwner()
    @Environment(\.wide) private var wide

    var body: some View {
        let model = owner.models.archive()
        Observed(model.state) { state in
            List {
                // A refresh that failed leaves what was there.
                if let failure = state.failure, !(state.archive?.isEmpty ?? true) {
                    FailureRow(failure: failure) { model.refresh() }
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                }
                if let archive = state.archive {
                    issues(SharedWords.shared.archiveIssues, archive.issues) { model.unarchive(issueId: $0) }
                    issues(SharedWords.shared.archiveDeleted, archive.deleted, note: SharedWords.shared.archiveKept(count: archive.keptDays)) {
                        model.restore(issueId: $0)
                    }
                    away(SharedWords.shared.archiveProjects, archive.projects)
                    away(SharedWords.shared.archiveCycles, archive.cycles)
                }
            }
            .canvasList()
            .overlay {
                if state.loading {
                    QuietScreen(title: SharedWords.shared.pageLoading)
                } else if let failure = state.failure, state.archive?.isEmpty ?? true {
                    QuietScreen(title: failure.words) {
                        Button(SharedWords.shared.listRetry) { model.refresh() }
                    }
                } else if state.team == nil {
                    QuietScreen(title: SharedWords.shared.triageNoTeam)
                } else if state.archive?.isEmpty ?? true {
                    QuietScreen(title: SharedWords.shared.archiveEmpty)
                }
            }
            .refreshable { model.refresh() }
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    if !wide { ComposeButton() }
                    TeamMenu(teams: state.teams, chosen: state.team) { model.choose(team: $0) }
                    Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                        Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                    }
                }
            }
            .wideTitle(SharedWords.shared.navArchive, symbol: "archivebox", wide: wide)
        }
        .navigationTitle(SharedWords.shared.navArchive)
        .askingAgain { model.refresh() }
    }

    @ViewBuilder
    private func issues(
        _ title: String,
        _ rows: [PutAwayIssue],
        note: String? = nil,
        restore: @escaping (String) -> Void
    ) -> some View {
        if !rows.isEmpty {
            Section {
                ForEach(rows) { issue in
                    HStack(spacing: 12) {
                        words(issue.title, "\(issue.identifier) · \(Times.shared.ago(at: issue.at))")
                        Button(SharedWords.shared.pageRestore) { restore(issue.id) }
                            .buttonStyle(.borderless)
                            .frame(minHeight: 44)
                            .accessibilityLabel(SharedWords.shared.archiveRestoreOne(id: issue.identifier))
                    }
                    .listRowBackground(Color.clear)
                }
            } header: {
                Text(note.map { "\(title) · \($0)" } ?? title).textCase(nil)
            }
        }
    }

    @ViewBuilder
    private func away(_ title: String, _ rows: [PutAway]) -> some View {
        if !rows.isEmpty {
            Section {
                ForEach(rows) { row in
                    words(row.name, Times.shared.ago(at: row.at))
                        .listRowBackground(Color.clear)
                }
            } header: {
                Text(title).textCase(nil)
            }
        }
    }

    private func words(_ title: String, _ detail: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).lineLimit(2)
            Text(detail).font(.caption).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
