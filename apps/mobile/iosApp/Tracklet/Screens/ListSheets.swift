/// The sheets of a list: display options, filter and the choices of a property.

@preconcurrency import Shared
import SwiftUI

/// The sheet lying over a list: how it is laid out, what narrows it, or one issue's property.
struct ListSheet: View {
    let state: IssueListState
    let model: IssueListViewModel
    /// Whether a list or a board may be chosen: in a wide window only.
    var layouts = false

    var body: some View {
        if let overlay = state.overlay {
            switch onEnum(of: overlay) {
            case .display:
                DisplaySheet(view: state.choice.view, layouts: layouts) { view in
                    model.see(choice: ListChoice(view: view, filter: state.choice.filter))
                } onClose: {
                    model.close()
                }
            case .filter:
                FilterSheet(filter: state.choice.filter, directory: state.directory) { filter in
                    model.see(choice: ListChoice(view: state.choice.view, filter: filter))
                } onClose: {
                    model.close()
                }
            case .property(let asked):
                if let issue = state.acting, let directory = state.directory {
                    PropertySheet(property: asked.property, issue: issue, directory: directory) { edit in
                        model.edit(edit: edit)
                    } onClose: {
                        model.close()
                    }
                }
            case .actions:
                // Rows offer these in the system's context menu instead.
                Color.clear.onAppear { model.close() }
            case .peek:
                // The quick look is for wide windows with a keyboard; phones never open it.
                Color.clear.onAppear { model.close() }
            case .saveView:
                // Saved views are kept from wide windows only; phones never open this.
                Color.clear.onAppear { model.close() }
            }
        }
    }
}

/// A sheet with a title and a way to close it.
struct SheetFrame<Content: View>: View {
    let title: String
    let onClose: () -> Void
    var detents: Set<PresentationDetent> = [.medium, .large]
    @ViewBuilder var content: Content

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(SharedWords.shared.viewClose, systemImage: "xmark", action: onClose).tint(.primary)
                    }
                }
        }
        .presentationDetents(detents)
    }
}

private struct DisplaySheet: View {
    let view: Shared.ListView
    let layouts: Bool
    let onChange: (Shared.ListView) -> Void
    let onClose: () -> Void

    var body: some View {
        SheetFrame(title: SharedWords.shared.listDisplayOptions, onClose: onClose) {
            Form {
                if layouts {
                    Picker(SharedWords.shared.viewLayout, selection: layout) {
                        Text(SharedWords.shared.chooseList).tag(ListLayout.list)
                        Text(SharedWords.shared.chooseBoard).tag(ListLayout.board)
                    }
                    .pickerStyle(.segmented)
                }
                Picker(SharedWords.shared.viewGrouping, selection: grouping) {
                    ForEach(Grouping.allCases, id: \.self) { Text($0.label()).tag($0) }
                }
                if layouts && view.layout == .board {
                    Picker(SharedWords.shared.viewLanes, selection: lanes) {
                        ForEach(Grouping.allCases.filter { $0 == Grouping.none || $0.makesLanes }, id: \.self) {
                            Text($0 == Grouping.none ? SharedWords.shared.viewNoLanes : $0.label()).tag($0)
                        }
                    }
                }
                Picker(SharedWords.shared.viewOrdering, selection: ordering) {
                    ForEach(Ordering.allCases, id: \.self) { Text($0.label()).tag($0) }
                }
                Picker(SharedWords.shared.viewCompletedIssues, selection: completed) {
                    ForEach(Completed.allCases, id: \.self) { Text($0.label()).tag($0) }
                }
                Toggle(SharedWords.shared.viewShowSub, isOn: subIssues)
            }
        }
    }

    private var grouping: Binding<Grouping> {
        Binding(get: { view.grouping }, set: { change(grouping: $0) })
    }

    private var ordering: Binding<Ordering> {
        Binding(get: { view.ordering }, set: { change(ordering: $0) })
    }

    private var completed: Binding<Completed> {
        Binding(get: { view.completed }, set: { change(completed: $0) })
    }

    private var subIssues: Binding<Bool> {
        Binding(get: { view.subIssues }, set: { change(subIssues: $0) })
    }

    private var layout: Binding<ListLayout> {
        Binding(get: { view.layout }, set: { change(layout: $0) })
    }

    private var lanes: Binding<Grouping> {
        Binding(get: { view.lanes }, set: { change(lanes: $0) })
    }

    private func change(
        grouping: Grouping? = nil,
        ordering: Ordering? = nil,
        completed: Completed? = nil,
        subIssues: Bool? = nil,
        layout: ListLayout? = nil,
        lanes: Grouping? = nil
    ) {
        onChange(Shared.ListView(
            grouping: grouping ?? view.grouping,
            ordering: ordering ?? view.ordering,
            completed: completed ?? view.completed,
            subIssues: subIssues ?? view.subIssues,
            layout: layout ?? view.layout,
            lanes: lanes ?? view.lanes
        ))
    }
}

private struct FilterSheet: View {
    let filter: IssueFilter
    let directory: Directory?
    let onChange: (IssueFilter) -> Void
    let onClose: () -> Void

    var body: some View {
        SheetFrame(title: SharedWords.shared.listFilter, onClose: onClose) {
            List {
                if !filter.isEmpty {
                    Button(SharedWords.shared.viewClearFilters) { onChange(.none) }
                }
                Section(SharedWords.shared.propertyStatus) {
                    ForEach(StateKind.allCases, id: \.self) { kind in
                        ChoiceRow(title: kind.label(), selected: filter.statuses.contains(kind)) {
                            change(statuses: filter.statuses.symmetricDifference([kind]))
                        } leading: {
                            StatusGlyph(kind: kind)
                        }
                    }
                }
                Section(SharedWords.shared.propertyPriority) {
                    ForEach(Priority.allCases, id: \.self) { priority in
                        ChoiceRow(
                            title: priority.label(),
                            selected: filter.priorities.contains(priority)
                        ) {
                            change(priorities: filter.priorities.symmetricDifference([priority]))
                        } leading: {
                            PriorityGlyph(priority: priority)
                        }
                    }
                }
                if !people.isEmpty {
                    Section(SharedWords.shared.propertyAssignee) {
                        ChoiceRow(title: SharedWords.shared.propertyNoAssignee, selected: filter.assigneeIds.contains(unassigned)) {
                            change(assigneeIds: filter.assigneeIds.symmetricDifference([unassigned]))
                        } leading: {
                            Image(systemName: "person.crop.circle.dashed").foregroundStyle(.secondary)
                        }
                        ForEach(people, id: \.id) { person in
                            ChoiceRow(title: person.name, selected: filter.assigneeIds.contains(person.id)) {
                                change(assigneeIds: filter.assigneeIds.symmetricDifference([person.id]))
                            } leading: {
                                Avatar(person: person, size: 20)
                            }
                        }
                    }
                }
                if !labels.isEmpty {
                    Section(SharedWords.shared.propertyLabels) {
                        ForEach(labels) { label in
                            ChoiceRow(title: label.name, selected: filter.labelIds.contains(label.id)) {
                                change(labelIds: filter.labelIds.symmetricDifference([label.id]))
                            } leading: {
                                Dot(label.color)
                            }
                        }
                    }
                }
                if let projects = directory?.projects, !projects.isEmpty {
                    Section(SharedWords.shared.navProjects) {
                        ForEach(projects) { project in
                            ChoiceRow(title: project.name, selected: filter.projectIds.contains(project.id)) {
                                change(projectIds: filter.projectIds.symmetricDifference([project.id]))
                            } leading: {
                                ProjectMark(icon: project.icon, color: project.color, size: 18)
                            }
                        }
                    }
                }
            }
        }
    }

    private var labels: [IssueLabel] {
        (directory?.labels ?? []).sorted { $0.name.lowercased() < $1.name.lowercased() }
    }

    private var people: [Person] {
        (directory?.members(keeping: Array(filter.assigneeIds)) ?? []).sorted { $0.name.lowercased() < $1.name.lowercased() }
    }

    private var unassigned: String { IssueFilter.companion.UNASSIGNED }

    private func change(
        statuses: Set<StateKind>? = nil,
        priorities: Set<Priority>? = nil,
        labelIds: Set<String>? = nil,
        projectIds: Set<String>? = nil,
        assigneeIds: Set<String>? = nil
    ) {
        onChange(IssueFilter(
            statuses: statuses ?? filter.statuses,
            priorities: priorities ?? filter.priorities,
            labelIds: labelIds ?? filter.labelIds,
            projectIds: projectIds ?? filter.projectIds,
            assigneeIds: assigneeIds ?? filter.assigneeIds
        ))
    }
}

/// The options of `property` for `issue`. A choice is reported and the sheet closed; labels are
/// several, so theirs stays until it is closed.
struct PropertySheet: View {
    let property: IssueProperty
    let issue: Issue
    let directory: Directory
    var milestones: [Milestone] = []
    let onEdit: (any IssueEdit) -> Void
    let onClose: () -> Void
    @State private var words = ""
    @State private var dating = false

    var body: some View {
        SheetFrame(title: property.title, onClose: onClose) {
            if dating {
                DayPicker(day: issue.dueOn?.int64Value ?? Times.shared.today()) { day in
                    onEdit(IssueEditDue(day: KotlinLong(value: day)))
                    onClose()
                }
            } else if property.searched {
                choices.searchable(text: $words, placement: .navigationBarDrawer(displayMode: .always))
            } else {
                choices
            }
        }
    }

    private var choices: some View {
        List {
            ForEach(options) { option in
                ChoiceRow(title: option.title, selected: option.selected, detail: option.detail) {
                    guard let edit = option.edit else {
                        dating = true
                        return
                    }
                    onEdit(edit)
                    if !property.several { onClose() }
                } leading: {
                    OptionMarkView(mark: option.mark)
                }
            }
        }
    }

    private var options: [PropertyOption] {
        BridgeKt.optionsOf(
            property: property,
            issue: issue,
            directory: directory,
            words: words,
            milestones: milestones
        )
    }
}

private struct OptionMarkView: View {
    let mark: any OptionMark

    var body: some View {
        switch onEnum(of: mark) {
        case .status(let status): StatusGlyph(kind: status.kind, name: status.name)
        case .urgency(let urgency): PriorityGlyph(priority: urgency.priority)
        case .who(let who): Avatar(person: who.person, size: 22)
        case .colour(let colour): Dot(colour.color)
        case .of(let of):
            Image(systemName: symbol(of: of.property))
                .foregroundStyle(of.color.map { Color(server: $0) } ?? Color.secondary)
        }
    }
}

/// A day chosen from the system's calendar.
struct DayPicker: View {
    let onChoose: (Int64) -> Void
    @State private var date: Date

    init(day: Int64, onChoose: @escaping (Int64) -> Void) {
        _date = State(initialValue: Days.date(day))
        self.onChoose = onChoose
    }

    var body: some View {
        ScrollView {
            DatePicker(SharedWords.shared.viewDate, selection: $date, displayedComponents: .date)
                .datePickerStyle(.graphical)
                .padding(.horizontal)
            MainButton(title: SharedWords.shared.viewSetDate) { onChoose(Days.of(date)) }
                .padding()
        }
    }
}
