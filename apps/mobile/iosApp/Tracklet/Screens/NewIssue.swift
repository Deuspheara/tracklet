@preconcurrency import Shared
import SwiftUI

/// The new issue sheet: close, team and create over a title and a description.
struct NewIssueScreen: View {
    /// Kept by the tabs, so that closing the sheet does not lose what was typed.
    let owner: ScreenOwner
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let model = owner.models.composer()
        NavigationStack {
            Observed(model.state) { state in
                Draft(state: state, model: model)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(SharedWords.shared.viewCancel, systemImage: "xmark") { dismiss() }.tint(.primary)
                        }
                        ToolbarItem(placement: .principal) {
                            Menu(state.team?.name ?? SharedWords.shared.composeNoTeam) {
                                ForEach(state.teams) { team in
                                    Button(team.name) { model.on(event: NewIssueEventTeamChosen(team: team)) }
                                }
                            }
                            .fontWeight(.medium)
                            .tint(.primary)
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button(SharedWords.shared.composeCreate, systemImage: "arrow.up") {
                                model.on(event: NewIssueEventCreate.shared)
                            }
                            .disabled(!state.canCreate)
                        }
                    }
                    .onChange(of: state.created, initial: true) { _, created in
                        guard created else { return }
                        dismiss()
                        model.sent()
                    }
            }
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

private struct Draft: View {
    let state: NewIssueState
    let model: NewIssueViewModel
    @State private var title = ""
    @State private var description = ""
    @State private var chosen: TextSelection?
    @FocusState private var typingTitle: Bool

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let failure = state.failure {
                    Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
                }
                TextField(SharedWords.shared.pageTitle, text: $title, axis: .vertical)
                    .font(.title2.weight(.semibold))
                    .remeasuredWithTextSize()
                    .focused($typingTitle)
                    .typed($title, kept: state.title) { model.on(event: NewIssueEventTitleChanged(value: $0)) }
                TextField(SharedWords.shared.composeDescription, text: $description, selection: $chosen, axis: .vertical)
                    .lineLimit(3...)
                    .remeasuredWithTextSize()
                    .typed($description, kept: state.description_) {
                        model.on(event: NewIssueEventDescriptionChanged(value: $0))
                    }
                MentionChoices(text: $description, chosen: $chosen, people: state.directory?.members(keeping: [String]()) ?? []) {
                    model.on(event: NewIssueEventMentioned(person: $0))
                }
                ForEach(state.subIssues.indices, id: \.self) { index in
                    SubIssueField(index: index, kept: state.subIssues[index], model: model)
                }
                ForEach(state.files) { file in
                    HStack(spacing: 12) {
                        FileMark(name: file.name, contentType: contentTypeFor(filename: file.name) ?? "") {
                            guard let bytes = try? await model.fileBytes(id: file.id) else { return nil }
                            return BridgeKt.dataOf(bytes: bytes) as Data
                        }
                        Text(file.name).font(.subheadline).lineLimit(1).truncationMode(.middle)
                        Spacer()
                        // A draft kept by an earlier version did not say its size.
                        if file.size > 0 {
                            Text(PageWordsKt.fileSize(bytes: file.size)).font(.caption).foregroundStyle(.secondary)
                        }
                        Button {
                            model.on(event: NewIssueEventFileRemoved(id: file.id))
                        } label: {
                            Image(systemName: "xmark").frame(width: 44, height: 44).contentShape(Rectangle())
                        }
                        .tint(.secondary)
                        .accessibilityLabel(SharedWords.shared.composeRemoveFile(name: file.name))
                    }
                    .frame(minHeight: 44)
                }
                Button(SharedWords.shared.composeAddSubIssue, systemImage: "plus") { model.on(event: NewIssueEventSubIssueAdded.shared) }
                    .tint(.secondary)
                    .frame(minHeight: 44)
                if state.written {
                    AskedButton(words: SharedWords.shared.composeDiscardDraft) {
                        model.on(event: NewIssueEventDiscard.shared)
                    } label: {
                        Text(SharedWords.shared.composeDiscardDraft)
                    }
                    .frame(minHeight: 44)
                }
            }
            .padding(20)
        }
        .scrollDismissesKeyboard(.interactively)
        .safeAreaInset(edge: .bottom) { properties }
        .onAppear { typingTitle = true }
        .sheet(isPresented: Binding(
            get: { state.picking != nil },
            set: { if !$0 { model.on(event: NewIssueEventPick(property: nil)) } }
        )) {
            if let property = state.picking, let directory = state.directory {
                PropertySheet(property: property, issue: state.issue, directory: directory) {
                    model.on(event: NewIssueEventEdit(edit: $0))
                } onClose: {
                    model.on(event: NewIssueEventPick(property: nil))
                }
            }
        }
        .sheet(isPresented: Binding(
            get: { state.attaching },
            set: { if !$0 { model.on(event: NewIssueEventAttaching(choosing: false)) } }
        )) {
            AttachSheet(
                onFile: { model.on(event: NewIssueEventFilePicked(name: $0, bytes: $1)) },
                onClose: { model.on(event: NewIssueEventAttaching(choosing: false)) }
            )
        }
    }

    /// The draft's properties, above the keyboard.
    @ViewBuilder
    private var properties: some View {
        if let directory = state.directory {
            let issue = state.issue
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    Chip(name: SharedWords.shared.pageAttach, label: SharedWords.shared.composeAttachShort, quiet: true) {
                        model.on(event: NewIssueEventAttaching(choosing: true))
                    } leading: {
                        mark("paperclip")
                    }
                    let status = directory.state(id: issue.stateId)
                    Chip(name: SharedWords.shared.pageField(property: SharedWords.shared.propertyStatus, value: status?.name ?? ""), label: status?.name ?? SharedWords.shared.propertyStatus, action: pick(.status)) {
                        StatusGlyph(kind: status?.kind ?? .backlog)
                    }
                    let unset = issue.priority == .none
                    Chip(
                        name: SharedWords.shared.propertyPriorityIs(priority: issue.priority.label()),
                        label: unset ? SharedWords.shared.propertyPriority : issue.priority.label(),
                        quiet: unset,
                        action: pick(.priority)
                    ) { PriorityGlyph(priority: issue.priority) }
                    let assignee = directory.person(id: issue.assigneeId)
                    Chip(
                        name: SharedWords.shared.pageField(property: SharedWords.shared.propertyAssignee, value: assignee?.name ?? SharedWords.shared.pageNone),
                        label: assignee?.name.split(separator: " ").first.map(String.init) ?? SharedWords.shared.propertyAssignee,
                        quiet: assignee == nil,
                        action: pick(.assignee)
                    ) {
                        if let assignee {
                            Avatar(person: assignee, size: 20)
                        } else {
                            mark("person.crop.circle")
                        }
                    }
                    let labels = issue.labelIds.compactMap { directory.label(id: $0) }
                    Chip(
                        name: SharedWords.shared.pageField(
                            property: SharedWords.shared.propertyLabels,
                            value: labels.isEmpty ? SharedWords.shared.pageNone : labels.map(\.name).joined(separator: ", ")
                        ),
                        label: labels.isEmpty ? SharedWords.shared.propertyLabels
                            : labels.count == 1 ? labels[0].name : SharedWords.shared.pageLabelCount(count: Int32(labels.count)),
                        quiet: labels.isEmpty,
                        action: pick(.labels)
                    ) {
                        if let first = labels.first {
                            Dot(first.color)
                        } else {
                            mark("tag")
                        }
                    }
                    let project = directory.project(id: issue.projectId)
                    Chip(
                        name: SharedWords.shared.pageField(property: SharedWords.shared.propertyProject, value: project?.name ?? SharedWords.shared.pageNone),
                        label: project?.name ?? SharedWords.shared.propertyProject,
                        quiet: project == nil,
                        action: pick(.project)
                    ) {
                        if let project {
                            ProjectMark(icon: project.icon, color: project.color, size: 18)
                        } else {
                            mark("cube")
                        }
                    }
                    let due = issue.dueOn.map { Times.shared.day(day: $0.int64Value) }
                    Chip(
                        name: SharedWords.shared.pageField(property: SharedWords.shared.propertyDue, value: due ?? SharedWords.shared.pageNone),
                        label: due ?? SharedWords.shared.propertyDue,
                        quiet: due == nil,
                        action: pick(.due)
                    ) { mark("calendar") }
                }
                .padding(.horizontal, 16)
            }
            .padding(.vertical, 8)
            .background(.bar)
        }
    }

    private func pick(_ property: IssueProperty) -> () -> Void {
        { model.on(event: NewIssueEventPick(property: property)) }
    }

    private func mark(_ symbol: String) -> some View {
        Image(systemName: symbol).font(.footnote).foregroundStyle(.secondary)
    }
}

private struct SubIssueField: View {
    let index: Int
    let kept: String
    let model: NewIssueViewModel
    @State private var words = ""

    var body: some View {
        HStack {
            TextField(SharedWords.shared.composeSubIssueTitle, text: $words)
                .typed($words, kept: kept) {
                    model.on(event: NewIssueEventSubIssueChanged(index: Int32(index), title: $0))
                }
            Button {
                model.on(event: NewIssueEventSubIssueRemoved(index: Int32(index)))
            } label: {
                Image(systemName: "xmark").frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .tint(.secondary)
            .accessibilityLabel(SharedWords.shared.composeRemoveSubIssue(number: Int32(index + 1)))
        }
        .frame(minHeight: 44)
    }
}
