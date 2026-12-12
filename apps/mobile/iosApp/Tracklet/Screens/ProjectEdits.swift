@preconcurrency import Shared
import SwiftUI

/// Which of a project's two days is being picked on the calendar.
enum ProjectDay: String, Identifiable {
    case start, target

    var id: String { rawValue }
}

/// How far the project is, changed from a menu.
struct ProjectStatusChip: View {
    let project: ProjectInfo
    let onPick: (ProjectStatus) -> Void

    var body: some View {
        let status = project.status.label()
        Menu {
            Picker(String(localized: "phone.project.status"), selection: Binding(get: { project.status }, set: { onPick($0) })) {
                ForEach(ProjectStatus.allCases, id: \.self) { choice in
                    Text(choice.label()).tag(choice)
                }
            }
        } label: {
            Chip(name: String(format: String(localized: "phone.project.statusIs"), status), label: status) {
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
            Picker(String(localized: "phone.project.lead"), selection: Binding(get: { project.leadId }, set: { onPick($0) })) {
                Text(String(localized: "phone.project.noLead")).tag(String?.none)
                ForEach(directory?.members(keeping: [project.leadId].compactMap { $0 }) ?? []) { (person: Person) in
                    Text(person.name).tag(String?.some(person.id))
                }
            }
        } label: {
            let name = lead.map { String(format: String(localized: "phone.project.leadIs"), $0.name) }
                ?? String(localized: "phone.project.leadNone")
            Chip(name: name, label: lead?.name ?? String(localized: "phone.project.noLead"), quiet: lead == nil) {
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
                Button(String(localized: "phone.project.pickDay"), systemImage: "calendar") { onPick() }
                Button(String(localized: "phone.project.removeDate"), systemImage: "xmark", role: .destructive) { onRemove() }
            } label: {
                dated(Times.shared.day(day: day))
            }
            .buttonStyle(.plain)
        } else {
            Button(action: onPick) { empty }
                .buttonStyle(.plain)
        }
    }

    private func dated(_ date: String) -> some View {
        let first = which == .start
        return chip(
            String(format: first ? String(localized: "phone.project.starts") : String(localized: "phone.project.targets"), date),
            name: String(format: first ? String(localized: "phone.project.startDateIs") : String(localized: "phone.project.targetDateIs"), date)
        )
    }

    private var empty: some View {
        let first = which == .start
        return chip(
            first ? String(localized: "phone.project.addStart") : String(localized: "phone.project.addTarget"),
            name: first ? String(localized: "phone.project.startDateNone") : String(localized: "phone.project.targetDateNone")
        )
    }

    private func chip(_ words: String, name: String) -> some View {
        Chip(name: name, label: words, quiet: day == nil) {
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
    @State private var leaving = false

    var body: some View {
        NavigationStack {
            Form {
                Picker(String(localized: "phone.project.health"), selection: $health) {
                    ForEach(Health.allCases, id: \.self) { choice in
                        Text(choice.label()).tag(choice)
                    }
                }
                .pickerStyle(.segmented)
                .listRowBackground(Color.clear)
                TextField(String(localized: "phone.project.how"), text: $words, axis: .vertical)
                    .lineLimit(6...)
                if let failure = state.postFailure {
                    Text(failure.words).foregroundStyle(Palette.danger)
                }
            }
            .navigationTitle(String(localized: "phone.project.writeUpdate"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(String(localized: "phone.project.cancel")) {
                        if words.isEmpty { model.writing(open: false) } else { leaving = true }
                    }
                    .confirmationDialog(SharedWords.shared.describeDiscard, isPresented: $leaving) {
                        Button(SharedWords.shared.describeDiscard, role: .destructive) { model.writing(open: false) }
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(String(localized: "phone.project.postShort")) { model.postUpdate(health: health, body: words) }
                        .disabled(state.saving || words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        // Words typed are not lost to a swipe.
        .interactiveDismissDisabled(!words.isEmpty)
    }
}
