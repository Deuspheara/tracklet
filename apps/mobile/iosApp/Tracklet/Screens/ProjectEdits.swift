@preconcurrency import Shared
import SwiftUI

/// Which of a project's two days is being picked on the calendar.
enum ProjectDay: String, Identifiable {
    case start = "Start"
    case target = "Target"

    var id: String { rawValue }
}

/// How far the project is, changed from a menu.
struct ProjectStatusChip: View {
    let project: ProjectInfo
    let onPick: (ProjectStatus) -> Void

    var body: some View {
        let status = project.status.label()
        Menu {
            Picker("Status", selection: Binding(get: { project.status }, set: { onPick($0) })) {
                ForEach(ProjectStatus.allCases, id: \.self) { choice in
                    Text(choice.label()).tag(choice)
                }
            }
        } label: {
            Chip(name: "Status: \(status)", label: status) {
                StatusGlyph(kind: project.status.glyph(), name: status)
            }
        }
        .buttonStyle(.plain)
    }
}

struct ProjectLeadChip: View {
    let project: ProjectInfo
    let directory: Directory?
    let onPick: (String?) -> Void

    var body: some View {
        let lead = directory?.person(id: project.leadId)
        Menu {
            Picker("Lead", selection: Binding(get: { project.leadId }, set: { onPick($0) })) {
                Text("No lead").tag(String?.none)
                ForEach(directory?.people ?? []) { (person: Person) in
                    Text(person.name).tag(String?.some(person.id))
                }
            }
        } label: {
            Chip(name: "Lead: \(lead?.name ?? "None")", label: lead?.name ?? "No lead", quiet: lead == nil) {
                if let lead { Avatar(person: lead, size: 20) }
            }
        }
        .buttonStyle(.plain)
    }
}

/// The start or target day: picked on a calendar, or removed.
struct ProjectDayChip: View {
    let which: ProjectDay
    /// Days counted since 1970-01-01.
    let day: Int64?
    let onPick: () -> Void
    let onRemove: () -> Void

    var body: some View {
        if let day {
            Menu {
                Button("Pick another day", systemImage: "calendar") { onPick() }
                Button("Remove date", systemImage: "xmark", role: .destructive) { onRemove() }
            } label: {
                chip("\(which.rawValue) \(Times.shared.day(day: day))", name: Times.shared.day(day: day))
            }
            .buttonStyle(.plain)
        } else {
            Button(action: onPick) { chip("Add \(which.rawValue.lowercased()) date", name: "None") }
                .buttonStyle(.plain)
        }
    }

    private func chip(_ words: String, name: String) -> some View {
        Chip(name: "\(which.rawValue) date: \(name)", label: words, quiet: day == nil) {
            Image(systemName: "calendar")
        }
    }
}

/// How the project goes, in a person's words.
struct ProjectUpdateSheet: View {
    let state: ProjectState
    let model: ProjectViewModel
    @State private var health = Health.onTrack
    @State private var words = ""

    var body: some View {
        NavigationStack {
            Form {
                Picker("Health", selection: $health) {
                    ForEach(Health.allCases, id: \.self) { choice in
                        Text(choice.label()).tag(choice)
                    }
                }
                .pickerStyle(.segmented)
                .listRowBackground(Color.clear)
                TextField("How is it going?", text: $words, axis: .vertical)
                    .lineLimit(6...)
                if let failure = state.postFailure {
                    Text(failure.words).foregroundStyle(Palette.danger)
                }
            }
            .navigationTitle("Write an update")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { model.writing(open: false) }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Post") { model.postUpdate(health: health, body: words) }
                        .disabled(state.saving || words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        // Words typed are not lost to a swipe.
        .interactiveDismissDisabled(!words.isEmpty)
    }
}
