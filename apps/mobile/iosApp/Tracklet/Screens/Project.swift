@preconcurrency import Shared
import SwiftUI

/// A project: how it stands, what was written about it, and its issues.
struct ProjectScreen: View {
    let id: String
    @State private var owner = ScreenOwner()
    @State private var picking: ProjectDay?
    @Environment(\.wide) private var wide

    var body: some View {
        let model = owner.models.project(id: id)
        Observed(model.state) { state in
            Group {
                if state.tab == .issues {
                    // The issues are asked for when their tab is first shown.
                    let list = owner.models.projectIssues(id: id)
                    Observed(list.state) { listed in
                        IssueList(state: listed, model: list, assignees: true) { tabs(state, model) }
                            .toolbar { toolbar(state, model, list: list) }
                    }
                    .askingAgain { list.shown() }
                } else {
                    List {
                        tabs(state, model)
                        if state.tab == .overview {
                            overview(state, model)
                        } else {
                            updates(state, model)
                        }
                        if let failure = state.failure, state.project != nil {
                            FailureRow(failure: failure) { model.refresh() }
                        }
                    }
                    .canvasList()
                    .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
                    .toolbar { toolbar(state, model, list: nil) }
                }
            }
            .sheet(isPresented: Binding(get: { state.choosing }, set: { model.choosing(open: $0) })) {
                Observed(model.state) { MarkSheet(state: $0, model: model) }
                    .presentationDetents([.medium, .large])
            }
            .sheet(isPresented: Binding(get: { state.writing }, set: { model.writing(open: $0) })) {
                Observed(model.state) { ProjectUpdateSheet(state: $0, model: model) }
                    .presentationDetents([.medium, .large])
            }
            .sheet(item: $picking) { which in
                let day = which == .start ? state.project?.startOn : state.project?.targetOn
                DayPicker(day: day?.int64Value ?? Times.shared.today()) { picked in
                    picking = nil
                    set(which, to: KotlinLong(value: picked), model)
                }
                .presentationDetents([.medium, .large])
            }
            .navigationTitle(state.name)
            .wideTitle(
                state.name,
                symbol: "cube",
                wide: wide,
                mark: AnyView(ProjectMark(icon: state.icon, color: state.color, size: 20))
            )
            .viewBar(wide) {
                GlassSegments(
                    choices: ProjectTab.allCases,
                    chosen: state.tab,
                    name: { $0.name.capitalized },
                    choose: { model.show(tab: $0) }
                )
                Spacer(minLength: 0)
            }
        }
        .navigationBarTitleDisplayMode(.large)
        .askingAgain { model.shown() }
    }

    /// The tabs of a phone's page; the iPad has them in its glass bar.
    @ViewBuilder
    private func tabs(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        if !wide { picker(state, model) }
    }

    private func picker(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        Picker("Page", selection: Binding(get: { state.tab }, set: { model.show(tab: $0) })) {
            ForEach(ProjectTab.allCases, id: \.self) { tab in
                Text(tab.name.capitalized).tag(tab)
            }
        }
        .pickerStyle(.segmented)
        .listRowSeparator(.hidden)
        .listRowBackground(Color.clear)
    }

    @ToolbarContentBuilder
    private func toolbar(
        _ state: ProjectState,
        _ model: ProjectViewModel,
        list: IssueListViewModel?
    ) -> some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            if wide {
                Button(
                    state.favorite ? "Remove from favorites" : "Favorite project",
                    systemImage: state.favorite ? "star.fill" : "star"
                ) { model.toggleFavorite() }
            } else {
                ComposeButton()
            }
            Menu("More options", systemImage: "ellipsis") {
                if state.project != nil {
                    Button("Write an update", systemImage: "square.and.pencil") { model.writing(open: true) }
                }
                if let list {
                    Section {
                        Button("Display options", systemImage: "slider.horizontal.3") {
                            list.open(what: ListOverlayDisplay.shared)
                        }
                        Button("Filter", systemImage: "line.3.horizontal.decrease") {
                            list.open(what: ListOverlayFilter.shared)
                        }
                    }
                }
                Button(
                    state.pinned ? "Unpin from tab bar" : "Pin project to tab bar",
                    systemImage: state.pinned ? "pin.slash" : "pin"
                ) { model.togglePin() }
                Button(
                    state.favorite ? "Remove from favorites" : "Favorite project",
                    systemImage: state.favorite ? "star.slash" : "star"
                ) { model.toggleFavorite() }
                Button("Change icon and colour", systemImage: "square.grid.2x2") { model.choosing(open: true) }
                Button("Copy link", systemImage: "link") {
                    guard let address = model.webAddress() else { return }
                    UIPasteboard.general.string = address
                    model.announce(words: "Link copied")
                }
                Button("Refresh", systemImage: "arrow.clockwise") {
                    model.refresh()
                    list?.refresh()
                }
            }
        }
    }

    /// Why a tab shows nothing: what it knows, or that it is still asking, or cannot.
    private func waiting(_ state: ProjectState, _ known: String?) -> some View {
        QuietScreen(title: known ?? state.failure?.words ?? "Loading…") {
            if state.failure != nil {
                Button("Try again") { owner.models.project(id: id).refresh() }
            }
        }
        .listRowSeparator(.hidden)
        .listRowBackground(Color.clear)
    }

    @ViewBuilder
    private func overview(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        if let project = state.project {
            Group {
                Text(project.summary.isEmpty ? "No description" : project.summary)
                    .foregroundStyle(project.summary.isEmpty ? .secondary : .primary)
                properties(project, state, model)
                if project.issues > 0 {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("\(project.done) of \(project.issues) issues done")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                        // The line above says it in words.
                        ProgressView(value: Double(project.done), total: Double(project.issues))
                            .tint(Palette.statusDone)
                            .accessibilityHidden(true)
                    }
                }
            }
            .listRowSeparator(.hidden)
            .listRowBackground(Color.clear)
        } else {
            waiting(state, state.missing ? "This project is no longer here" : nil)
        }
    }

    private func set(_ which: ProjectDay, to day: KotlinLong?, _ model: ProjectViewModel) {
        switch which {
        case .start: model.setStart(day: day)
        case .target: model.setTarget(day: day)
        }
    }

    private func properties(_ project: ProjectInfo, _ state: ProjectState, _ model: ProjectViewModel) -> some View {
        let directory = state.directory
        return VStack(alignment: .leading, spacing: 8) {
            Text("Properties").font(.subheadline).foregroundStyle(.secondary)
            Flow {
                ProjectStatusChip(project: project) { model.setStatus(status: $0) }
                    .disabled(state.saving)
                if let health = project.health {
                    Chip(name: "Health: \(health.label())", label: health.label()) {
                        Dot(color: color(of: health))
                    }
                }
                if project.priority != .none {
                    Chip(
                        name: "Priority: \(project.priority.label())",
                        label: project.priority.label()
                    ) { PriorityGlyph(priority: project.priority) }
                }
                ProjectLeadChip(project: project, directory: directory) { model.setLead(personId: $0) }
                    .disabled(state.saving)
                ForEach([ProjectDay.start, ProjectDay.target]) { which in
                    ProjectDayChip(
                        which: which,
                        day: (which == .start ? project.startOn : project.targetOn)?.int64Value,
                        onPick: { picking = which },
                        onRemove: { set(which, to: nil, model) }
                    )
                    .disabled(state.saving)
                }
                ForEach(project.teamIds.compactMap { directory?.team(id: $0) }) { team in
                    Chip(name: "Team: \(team.name)", label: team.key) { Image(systemName: "person.2") }
                }
                ForEach(project.labelIds.compactMap { directory?.label(id: $0) }) { label in
                    Chip(name: "Label: \(label.name)", label: label.name) { Dot(label.color) }
                }
            }
        }
    }

    @ViewBuilder
    private func updates(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        if state.project != nil {
            Button("Write an update", systemImage: "square.and.pencil") { model.writing(open: true) }
                .listRowBackground(Color.clear)
        }
        if let updates = state.updates, !updates.isEmpty {
            ForEach(updates) { (update: ProjectUpdate) in
                let author = state.directory?.person(id: update.authorId)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        if let author { Avatar(person: author) }
                        Text("\(author?.name ?? "Someone") · \(Times.shared.ago(at: update.at))")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    HStack(spacing: 8) {
                        Dot(color: color(of: update.health))
                        Text(update.health.label()).fontWeight(.semibold)
                    }
                    if !update.body.isEmpty { Text(update.body) }
                }
                .padding(.vertical, 6)
                .listRowBackground(Color.clear)
            }
        } else {
            waiting(state, state.updates != nil ? "No updates yet" : nil)
        }
    }

    private func color(of health: Health) -> Color {
        switch health {
        case .onTrack: Palette.ok
        case .atRisk: Palette.warn
        case .offTrack: Palette.danger
        }
    }
}
