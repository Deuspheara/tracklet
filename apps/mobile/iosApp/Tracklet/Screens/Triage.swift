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
        .navigationTitle(SharedWords.shared.navTriage)
        // An issue opened from here may have been given what the queue asks for.
        .askingAgain { model.refresh() }
    }
}

/// The days a snooze may last, with the words for them (as Android and the desktop).
private var snoozes: [(days: Int64, words: String)] {
    [
        (1, SharedWords.shared.triageTomorrow),
        (3, SharedWords.shared.triageThreeDays),
        (7, SharedWords.shared.triageWeek),
        (30, SharedWords.shared.triageMonth),
    ]
}

private var priorities: [String] {
    let words = SharedWords.shared
    return [
        words.priorityNone, words.priorityUrgent, words.priorityHigh, words.priorityMedium, words.priorityLow,
    ]
}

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
            // A refresh that failed leaves the issues that were there.
            if let failure = state.failure, hasRows {
                FailureRow(failure: failure) { model.refresh() }
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
            }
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
                Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                    Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                }
            }
        }
        .wideTitle(SharedWords.shared.navTriage, symbol: "tray.and.arrow.down", wide: wide)
    }

    private var hasRows: Bool { !(queue?.waiting.isEmpty ?? true) }

    @ViewBuilder
    private var empty: some View {
        if state.loading {
            QuietScreen(title: SharedWords.shared.pageLoading)
        } else if let failure = state.failure, !hasRows {
            QuietScreen(title: failure.words) {
                Button(SharedWords.shared.listRetry) { model.refresh() }
            }
        } else if state.team == nil {
            QuietScreen(title: SharedWords.shared.triageNoTeam)
        } else if let queue {
            if queue.waiting.isEmpty {
                QuietScreen(title: SharedWords.shared.triageEmpty, detail: queue.snoozed > 0 ? SharedWords.shared.triageSnoozedCount(count: queue.snoozed) : nil) {
                    if queue.snoozed > 0 {
                        Button(state.snoozedToo ? SharedWords.shared.triageHide : SharedWords.shared.triageShow) {
                            model.showSnoozed(too: !state.snoozedToo)
                        }
                    }
                }
            }
        } else {
            QuietScreen(title: SharedWords.shared.triageOff, detail: SharedWords.shared.triageOffDetail)
        }
    }

    private func putOff(_ queue: TriageQueue) -> some View {
        Button(state.snoozedToo ? SharedWords.shared.triageHide : SharedWords.shared.triageShowCount(count: queue.snoozed)) {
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
                    Text("\(issue.identifier) · \(issue.snoozedUntil != nil ? SharedWords.shared.triagePutOffWith(priority: priority) : priority)")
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
                .accessibilityLabel(SharedWords.shared.triageDecide(id: issue.identifier))
            }
        }
        .pointerRow()
        .listRowBackground(Color.clear)
        .contextMenu { if !busy { choices(issue) } }
        .swipeActions(edge: .leading) {
            if !busy {
                Button(SharedWords.shared.triageAccept, systemImage: "checkmark") { decide(issue, TriageVerdictAccept.shared) }
                    .tint(Palette.ok)
            }
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            if !busy {
                Button(SharedWords.shared.triageDecline, systemImage: "xmark") { decide(issue, TriageVerdictDecline.shared) }
                    .tint(Palette.danger)
                Button(SharedWords.shared.triageSnoozeDay, systemImage: "clock") { decide(issue, TriageVerdictSnooze(days: 1)) }
                    .tint(Palette.warn)
            }
        }
    }

    @ViewBuilder
    private func choices(_ issue: WaitingIssue) -> some View {
        Button(SharedWords.shared.triageAccept, systemImage: "checkmark") { decide(issue, TriageVerdictAccept.shared) }
        Button(SharedWords.shared.triageDecline, systemImage: "xmark") { decide(issue, TriageVerdictDecline.shared) }
        Menu(SharedWords.shared.triageSnooze, systemImage: "clock") {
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
                Picker(SharedWords.shared.chooseTeam, selection: Binding(get: { chosen ?? "" }, set: choose)) {
                    ForEach(teams) { team in
                        Text(team.name).tag(team.id)
                    }
                }
            } label: {
                Image(systemName: "person.2")
            }
            .accessibilityLabel(SharedWords.shared.pageField(property: SharedWords.shared.chooseTeam, value: teams.first { $0.id == chosen }?.name ?? ""))
        }
    }
}
