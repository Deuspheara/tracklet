@preconcurrency import Shared
import SwiftUI

extension TeamChoice: @retroactive Identifiable {}
extension WaitingIssue: @retroactive Identifiable {}

/// The issues waiting in a team's triage queue: accept, decline or put off each.
struct TriageScreen: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.triage()
        Observed(model.state) { state in
            TriageList(state: state, model: model)
        }
        .navigationTitle("Triage")
        // An issue opened from here may have been given what the queue asks for.
        .askingAgain { model.refresh() }
    }
}

/// The days a snooze may last, with the words for them (as Android and the desktop).
private let snoozes: [(days: Int64, words: String)] = [(1, "Tomorrow"), (3, "3 days"), (7, "A week"), (30, "A month")]
private let priorities = ["No priority", "Urgent", "High", "Medium", "Low"]

private struct TriageList: View {
    let state: TriageState
    let model: TriageViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide

    private var queue: TriageQueue? {
        guard let queue = state.queue, queue.enabled else { return nil }
        return queue
    }

    var body: some View {
        List {
            if let queue {
                ForEach(queue.waiting) { issue in
                    line(issue)
                }
                if queue.snoozed > 0 && !queue.waiting.isEmpty { putOff(queue) }
            }
        }
        .canvasList()
        .overlay { empty }
        .refreshable { model.refresh() }
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if !wide { ComposeButton() }
                TeamMenu(teams: state.teams, chosen: state.team) { model.choose(team: $0) }
                Menu("More options", systemImage: "ellipsis") {
                    Button("Refresh", systemImage: "arrow.clockwise") { model.refresh() }
                }
            }
        }
        .wideTitle("Triage", symbol: "tray.and.arrow.down", wide: wide)
    }

    @ViewBuilder
    private var empty: some View {
        if state.loading {
            QuietScreen(title: "Loading…")
        } else if let failure = state.failure {
            QuietScreen(title: failure.words) {
                Button("Try again") { model.refresh() }
            }
        } else if state.team == nil {
            QuietScreen(title: "You are in no team")
        } else if let queue {
            if queue.waiting.isEmpty {
                QuietScreen(title: "Nothing is waiting", detail: queue.snoozed > 0 ? "\(queue.snoozed) put off" : nil) {
                    if queue.snoozed > 0 {
                        Button(state.snoozedToo ? "Hide those put off" : "Show those put off") {
                            model.showSnoozed(too: !state.snoozedToo)
                        }
                    }
                }
            }
        } else {
            QuietScreen(title: "Triage is off for this team", detail: "A team's admin can turn it on in its settings.")
        }
    }

    private func putOff(_ queue: TriageQueue) -> some View {
        Button(state.snoozedToo ? "Hide those put off" : "Show \(queue.snoozed) put off") {
            model.showSnoozed(too: !state.snoozedToo)
        }
        .font(.subheadline)
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    private func line(_ issue: WaitingIssue) -> some View {
        let busy = state.deciding == issue.id
        let priority = priorities.indices.contains(Int(issue.priority)) ? priorities[Int(issue.priority)] : priorities[0]
        return HStack(spacing: 8) {
            Button {
                router.open(.issue(issue.id), from: pane)
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(issue.title).foregroundStyle(.primary).lineLimit(2)
                    Text("\(issue.identifier) · \(issue.snoozedUntil != nil ? "Put off · " : "")\(priority)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if busy {
                ProgressView().frame(minWidth: 44, minHeight: 44)
            } else {
                Menu {
                    choices(issue)
                } label: {
                    Image(systemName: "ellipsis.circle").frame(minWidth: 44, minHeight: 44)
                }
                .accessibilityLabel("Decide about \(issue.identifier)")
            }
        }
        .pointerRow()
        .listRowBackground(Color.clear)
        .contextMenu { if !busy { choices(issue) } }
        .swipeActions(edge: .leading) {
            if !busy {
                Button("Accept", systemImage: "checkmark") { decide(issue, TriageVerdictAccept.shared) }
                    .tint(Palette.ok)
            }
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            if !busy {
                Button("Decline", systemImage: "xmark") { decide(issue, TriageVerdictDecline.shared) }
                    .tint(Palette.danger)
                Button("Snooze a day", systemImage: "clock") { decide(issue, TriageVerdictSnooze(days: 1)) }
                    .tint(Palette.warn)
            }
        }
    }

    @ViewBuilder
    private func choices(_ issue: WaitingIssue) -> some View {
        Button("Accept", systemImage: "checkmark") { decide(issue, TriageVerdictAccept.shared) }
        Button("Decline", systemImage: "xmark") { decide(issue, TriageVerdictDecline.shared) }
        Menu("Snooze", systemImage: "clock") {
            ForEach(snoozes, id: \.days) { snooze in
                Button(snooze.words) { decide(issue, TriageVerdictSnooze(days: snooze.days)) }
            }
        }
    }

    private func decide(_ issue: WaitingIssue, _ verdict: any TriageVerdict) {
        model.decide(issueId: issue.id, verdict: verdict)
    }
}

/// The team whose page is shown, when the person is in more than one.
struct TeamMenu: View {
    let teams: [TeamChoice]
    let chosen: String?
    let choose: (String) -> Void

    var body: some View {
        if teams.count > 1 {
            Menu {
                Picker("Team", selection: Binding(get: { chosen ?? "" }, set: choose)) {
                    ForEach(teams) { team in
                        Text(team.name).tag(team.id)
                    }
                }
            } label: {
                Image(systemName: "person.2")
            }
            .accessibilityLabel("Team, \(teams.first { $0.id == chosen }?.name ?? "")")
        }
    }
}
