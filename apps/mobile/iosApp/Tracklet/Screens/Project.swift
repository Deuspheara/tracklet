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
                    name: { $0.label },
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
        Picker(String(localized: "phone.project.page"), selection: Binding(get: { state.tab }, set: { model.show(tab: $0) })) {
            ForEach(ProjectTab.allCases, id: \.self) { tab in
                Text(tab.label).tag(tab)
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
                    state.favorite ? String(localized: "phone.project.unfavorite") : String(localized: "phone.project.favorite"),
                    systemImage: state.favorite ? "star.fill" : "star"
                ) { model.toggleFavorite() }
            } else {
                ComposeButton()
            }
            Menu(String(localized: "phone.project.more"), systemImage: "ellipsis") {
                if state.project != nil {
                    Button(String(localized: "phone.project.writeUpdate"), systemImage: "square.and.pencil") { model.writing(open: true) }
                }
                if let list {
                    Section {
                        Button(String(localized: "phone.project.display"), systemImage: "slider.horizontal.3") {
                            list.open(what: ListOverlayDisplay.shared)
                        }
                        Button(String(localized: "phone.project.filter"), systemImage: "line.3.horizontal.decrease") {
                            list.open(what: ListOverlayFilter.shared)
                        }
                    }
                }
                Button(
                    state.pinned ? String(localized: "phone.project.unpin") : String(localized: "phone.project.pin"),
                    systemImage: state.pinned ? "pin.slash" : "pin"
                ) { model.togglePin() }
                Button(
                    state.favorite ? String(localized: "phone.project.unfavorite") : String(localized: "phone.project.favorite"),
                    systemImage: state.favorite ? "star.slash" : "star"
                ) { model.toggleFavorite() }
                Button(String(localized: "phone.project.changeMark"), systemImage: "square.grid.2x2") { model.choosing(open: true) }
                Button(String(localized: "phone.project.copyLink"), systemImage: "link") {
                    guard let address = model.webAddress() else { return }
                    UIPasteboard.general.string = address
                    model.announce(words: String(localized: "phone.project.linkCopied"))
                }
                Button(String(localized: "phone.project.refresh"), systemImage: "arrow.clockwise") {
                    model.refresh()
                    list?.refresh()
                }
            }
        }
    }

    /// Why a tab shows nothing: what it knows, or that it is still asking, or cannot.
    private func waiting(_ state: ProjectState, _ known: String?) -> some View {
        QuietScreen(title: known ?? state.failure?.words ?? String(localized: "phone.project.loading")) {
            if state.failure != nil {
                Button(String(localized: "phone.project.tryAgain")) { owner.models.project(id: id).refresh() }
            }
        }
        .listRowSeparator(.hidden)
        .listRowBackground(Color.clear)
    }

    @ViewBuilder
    private func overview(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        if let project = state.project {
            Group {
                Text(project.summary.isEmpty ? String(localized: "phone.project.noDescription") : project.summary)
                    .foregroundStyle(project.summary.isEmpty ? .secondary : .primary)
                properties(project, state, model)
                if project.issues > 0 {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(String(format: String(localized: "phone.project.done"), String(project.done), String(project.issues)))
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
            waiting(state, state.missing ? String(localized: "phone.project.gone") : nil)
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
            Text(String(localized: "phone.project.properties")).font(.subheadline).foregroundStyle(.secondary)
            Flow {
                ProjectStatusChip(project: project) { model.setStatus(status: $0) }
                    .disabled(state.saving)
                if let health = project.health {
                    Chip(name: String(format: String(localized: "phone.project.healthIs"), health.label()), label: health.label()) {
                        Dot(color: color(of: health))
                    }
                }
                if project.priority != .none {
                    Chip(
                        name: String(format: String(localized: "phone.project.priorityIs"), project.priority.label()),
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
                    Chip(name: String(format: String(localized: "phone.project.teamIs"), team.name), label: team.key) { Image(systemName: "person.2") }
                }
                ForEach(project.labelIds.compactMap { directory?.label(id: $0) }) { label in
                    Chip(name: String(format: String(localized: "phone.project.labelIs"), label.name), label: label.name) { Dot(label.color) }
                }
            }
        }
    }

    @ViewBuilder
    private func updates(_ state: ProjectState, _ model: ProjectViewModel) -> some View {
        if state.project != nil {
            Button(String(localized: "phone.project.writeUpdate"), systemImage: "square.and.pencil") { model.writing(open: true) }
                .listRowBackground(Color.clear)
        }
        if let updates = state.updates, !updates.isEmpty {
            ForEach(updates) { (update: ProjectUpdate) in
                let author = state.directory?.person(id: update.authorId)
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        if let author { Avatar(person: author) }
                        Text("\(author?.name ?? SharedWords.shared.noticeSomeone) · \(Times.shared.ago(at: update.at))")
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
            waiting(state, state.updates != nil ? String(localized: "phone.project.noUpdates") : nil)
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

private extension ProjectTab {
    var label: String {
        switch self {
        case .overview: String(localized: "phone.project.overview")
        case .updates: String(localized: "phone.project.updates")
        case .issues: String(localized: "phone.project.issues")
        }
    }
}
