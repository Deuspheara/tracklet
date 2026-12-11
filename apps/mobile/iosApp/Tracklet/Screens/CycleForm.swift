@preconcurrency import Shared
import SwiftUI

/// A cycle to make, or one to change: its name, what it is for, its first day and how many weeks
/// it lasts. A new one starts after the team's last and takes the next number.
struct CycleForm: View {
    let model: CyclesViewModel
    /// Absent to plan a new one.
    private let editing: CycleSummary?
    @Environment(\.dismiss) private var dismiss
    @State private var team: String
    @State private var name: String
    @State private var about: String
    /// The first day, once picked by hand.
    @State private var picked: Int64?
    @State private var weeks: Int32

    init(model: CyclesViewModel, editing: CycleSummary? = nil) {
        self.model = model
        self.editing = editing
        _team = State(initialValue: editing?.teamId ?? "")
        _name = State(initialValue: editing?.name ?? "")
        _about = State(initialValue: editing?.description_ ?? "")
        _picked = State(initialValue: editing?.startsOn)
        _weeks = State(initialValue: editing.map { NewCyclesKt.cycleWeeks(cycle: $0) } ?? 2)
    }

    var body: some View {
        Observed(model.state) { state in
            NavigationStack {
                form(state)
            }
            .onChange(of: state.saved) { dismiss() }
        }
        .onAppear { model.forming() }
        // Words typed are not lost to a swipe.
        .interactiveDismissDisabled(changed)
    }

    private var changed: Bool {
        name != (editing?.name ?? "") || about != (editing?.description_ ?? "")
            || picked != editing?.startsOn
            || weeks != (editing.map { NewCyclesKt.cycleWeeks(cycle: $0) } ?? 2)
            || (editing == nil && !team.isEmpty)
    }

    private func form(_ state: CyclesState) -> some View {
        let teams = state.teams.sorted { $0.value.localizedCompare($1.value) == .orderedAscending }
        let team = team.isEmpty ? teams.first?.key ?? "" : team
        let start = picked ?? NewCyclesKt.nextCycleStart(cycles: state.cycles, teamId: team, today: state.today)
        let end = editing.map { NewCyclesKt.editedCycleEnd(was: $0, startsOn: start, weeks: weeks) }
            ?? NewCyclesKt.cycleEnd(startsOn: start, weeks: weeks)
        let clash = NewCyclesKt.overlappedCycle(
            cycles: state.cycles,
            teamId: team,
            startsOn: start,
            endsOn: end,
            except: editing?.id
        )
        let words = SharedWords.shared
        return Form {
            Section {
                TextField(words.cyclesName, text: $name)
                TextField(words.cyclesDescription, text: $about, axis: .vertical)
                    .lineLimit(2...6)
            }
            Section {
                if editing == nil && teams.count > 1 {
                    Picker(words.cyclesTeam, selection: Binding(get: { team }, set: { self.team = $0; picked = nil })) {
                        ForEach(teams, id: \.key) { choice in
                            Text(choice.value).tag(choice.key)
                        }
                    }
                }
                DatePicker(
                    words.cyclesStarts,
                    selection: Binding(get: { Days.date(start) }, set: { picked = Days.of($0) }),
                    displayedComponents: .date
                )
                Picker(words.cyclesLength, selection: $weeks) {
                    ForEach(1...max(8, weeks), id: \.self) { count in
                        Text(words.cyclesWeeks(count: count)).tag(count)
                    }
                }
            } footer: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(words.cyclesEnds(day: Times.shared.day(day: end)))
                    if let clash {
                        Text(words.cyclesOverlaps(
                            name: clash.title,
                            from: Times.shared.day(day: clash.startsOn),
                            to: Times.shared.day(day: clash.endsOn)
                        ))
                        .foregroundStyle(Palette.danger)
                    }
                    if state.refused {
                        Text(editing == nil ? words.cyclesNotCreated : words.cyclesNotSaved)
                            .foregroundStyle(Palette.danger)
                    }
                }
            }
        }
        .navigationTitle(editing == nil ? words.cyclesNew : words.cyclesEdit)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) {
                Button(words.cyclesCancel) { dismiss() }
            }
            ToolbarItem(placement: .confirmationAction) {
                Button(editing == nil ? words.cyclesCreate : words.cyclesSave) {
                    send(state, team: team, start: start, end: end)
                }
                .disabled(state.busy || team.isEmpty || clash != nil)
            }
        }
    }

    private func send(_ state: CyclesState, team: String, start: Int64, end: Int64) {
        let named = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let told = about.trimmingCharacters(in: .whitespacesAndNewlines)
        if let editing {
            model.edit(cycleId: editing.id, edit: CycleEdit(
                name: named,
                startsOn: start,
                endsOn: end,
                description: told == editing.description_ ? nil : told
            ))
        } else {
            model.create(cycle: NewCycle(
                teamId: team,
                number: NewCyclesKt.nextCycleNumber(cycles: state.cycles, teamId: team),
                name: named,
                description: told,
                startsOn: start,
                endsOn: end
            ))
        }
    }
}
