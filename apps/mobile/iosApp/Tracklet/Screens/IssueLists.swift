/// Lists of issues: one's own, a team's, a saved view's, and the rows of each.

@preconcurrency import Shared
import SwiftUI

/// How many rows from the end the next page is asked for.
private let prefetch = 20

/// One's own issues: assigned, created or subscribed to.
struct MyIssuesScreen: View {
    @State private var owner = ScreenOwner()
    @Environment(\.wide) private var wide

    var body: some View {
        let model = owner.models.myIssues()
        Observed(model.state) { state in
            IssueList(state: state, model: model, assignees: state.filter != .assigned) {
                // The iPad has them in its glass bar instead.
                if !wide {
                    Picker(SharedWords.shared.chooseList, selection: Binding(get: { state.filter }, set: { model.choose(list: $0) })) {
                        ForEach(MyIssuesFilter.allCases, id: \.self) { list in
                            Text(list.label()).tag(list)
                        }
                    }
                    .pickerStyle(.segmented)
                    .listRowSeparator(.hidden)
                    .listRowBackground(Color.clear)
                }
            }
            .toolbar {
                if wide {
                    ToolbarItem(placement: .topBarTrailing) { WideComposeButton() }
                } else {
                    ToolbarItemGroup(placement: .topBarTrailing) {
                        ComposeButton()
                        Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                            Button(SharedWords.shared.listDisplayOptions, systemImage: "slider.horizontal.3") {
                                model.open(what: ListOverlayDisplay.shared)
                            }
                            Button(SharedWords.shared.listFilter, systemImage: "line.3.horizontal.decrease") {
                                model.open(what: ListOverlayFilter.shared)
                            }
                            Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                        }
                    }
                }
            }
            .wideTitle(SharedWords.shared.navMyIssues, symbol: "dot.viewfinder", wide: wide)
            .viewBar(wide) {
                GlassSegments(
                    choices: MyIssuesFilter.allCases,
                    chosen: state.filter,
                    name: { $0.label() },
                    choose: { model.choose(list: $0) }
                )
                Spacer(minLength: 0)
                ListBarButtons(state: state, model: model)
            }
        }
        .navigationTitle(SharedWords.shared.navMyIssues)
        .askingAgain { model.shown() }
    }
}

/// The iPad's round glass buttons of a list: its filter, which is marked while it narrows the list,
/// and its display options.
struct ListBarButtons: View {
    let state: IssueListState
    let model: IssueListViewModel

    var body: some View {
        if state.narrows {
            GlassRoundButton(
                title: state.choice.filter.parts > 0 ? SharedWords.shared.listFilterOn : SharedWords.shared.listFilter,
                symbol: "line.3.horizontal.decrease",
                on: state.choice.filter.parts > 0
            ) { model.open(what: ListOverlayFilter.shared) }
        }
        GlassRoundButton(title: SharedWords.shared.listDisplayOptions, symbol: "slider.horizontal.3") {
            model.open(what: ListOverlayDisplay.shared)
        }
    }
}

/// What a list of issues other than one's own is of.
enum ListOf: Hashable {
    case team(String)
    case view(String)
}

/// The issues of a team or of a saved view.
struct IssueListScreen: View {
    let subject: ListOf
    @State private var owner = ScreenOwner()
    @Environment(\.wide) private var wide

    var body: some View {
        let model: IssueListViewModel = switch subject {
        case .team(let id): owner.models.teamIssues(id: id)
        case .view(let id): owner.models.viewIssues(id: id)
        }
        let noun = if case .view = subject { "view" } else { "team" }
        Observed(model.state) { state in
            IssueList(state: state, model: model, assignees: true) { EmptyView() }
                .navigationTitle(state.title)
                .toolbar {
                    if wide {
                        ToolbarItem(placement: .topBarTrailing) {
                            Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                                favorite(state, model, noun: noun)
                                Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                            }
                        }
                        ToolbarItem(placement: .topBarTrailing) { WideComposeButton() }
                    } else {
                        ToolbarItemGroup(placement: .topBarTrailing) {
                            ComposeButton()
                            Menu(SharedWords.shared.listMoreOptions, systemImage: "ellipsis") {
                                Button(SharedWords.shared.listDisplayOptions, systemImage: "slider.horizontal.3") {
                                    model.open(what: ListOverlayDisplay.shared)
                                }
                                if state.narrows {
                                    Button(SharedWords.shared.listFilter, systemImage: "line.3.horizontal.decrease") {
                                        model.open(what: ListOverlayFilter.shared)
                                    }
                                }
                                favorite(state, model, noun: noun)
                                Button(SharedWords.shared.listRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                            }
                        }
                    }
                }
                .wideTitle(state.title, symbol: noun == "view" ? "square.stack.3d.up" : "person.2", wide: wide)
                .viewBar(wide) {
                    Spacer(minLength: 0)
                    ListBarButtons(state: state, model: model)
                }
        }
        .navigationBarTitleDisplayMode(.large)
        .askingAgain { model.shown() }
    }

    private func favorite(_ state: IssueListState, _ model: IssueListViewModel, noun: String) -> some View {
        Button(
            state.favorite ? SharedWords.shared.rowUnfavorite : (noun == "view" ? SharedWords.shared.listFavoriteView : SharedWords.shared.listFavoriteTeam),
            systemImage: state.favorite ? "star.slash" : "star"
        ) { model.toggleFavorite() }
    }
}

/// The issues of a list under its headings, with whatever comes first.
struct IssueList<Top: View>: View {
    let state: IssueListState
    let model: IssueListViewModel
    /// For a list where the assignees differ.
    let assignees: Bool
    @ViewBuilder var top: Top
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide

    @Environment(\.reportBoard) private var reportBoard
    /// A board is for a wide window, which has the room for columns.
    private var onBoard: Bool {
        wide && state.choice.view.layout == .board && !state.sections.isEmpty
    }

    var body: some View {
        Group {
            if onBoard {
                IssueBoard(state: state, model: model, assignees: assignees) {
                    router.open(.issue($0), from: pane)
                } top: {
                    VStack(spacing: 8) {
                        top
                        narrowed.padding(.horizontal, 16)
                    }
                }
            } else {
                ScrollViewReader { scroller in
                    rows
                        // The keyboard's row stays in sight.
                        .onChange(of: state.cursor) { _, cursor in
                            if let cursor { withAnimation { scroller.scrollTo(cursor) } }
                        }
                }
            }
        }
        .sheet(isPresented: overlayShown) {
            ListSheet(state: state, model: model, layouts: wide)
        }
        .onAppear { reportBoard?(onBoard) }
        .onChange(of: onBoard) { _, shown in reportBoard?(shown) }
        .onDisappear { reportBoard?(false) }
        // A board's arrows go between its columns, and ranges of rows are a list's.
        .answeringKeys(onBoard ? [.rows, .allRows, .board] : [.listRows, .allRows, .rows]) { command in
            answer(command)
        }
    }

    private var rows: some View {
        List {
            top
            narrowed
            ForEach(state.sections) { section in
                Section {
                    ForEach(section.rows) { row in
                        line(row).id(row.id)
                    }
                } header: {
                    SectionHead(name: section.name) { router.compose() }
                }
            }
            if let failure = state.failure, !state.sections.isEmpty {
                FailureRow(failure: failure) { model.refresh() }
            }
            if state.loadingMore {
                ProgressView()
                    .frame(maxWidth: .infinity)
                    .listRowSeparator(.hidden)
                    .listRowBackground(Color.clear)
                    .accessibilityLabel(SharedWords.shared.listLoadingMore)
            }
        }
        .canvasList()
        // The headings stand close to their rows.
        .listSectionSpacing(0)
        .overlay { empty }
        .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
    }

    private var overlayShown: Binding<Bool> {
        Binding(get: { state.overlay != nil }, set: { if !$0 { model.close() } })
    }

    private func line(_ row: IssueRowState) -> some View {
        Button {
            // Shift or Command with a click picks, as on the desktop; a plain click opens.
            if !isPad || !model.click(id: row.id, shift: HeldKeys.shift, primary: HeldKeys.command) {
                router.open(.issue(row.id), from: pane)
            }
        } label: {
            IssueRowView(row: row, showAssignee: assignees)
                .pointerRow()
        }
        .listRowBackground(background(of: row))
        .flushRow(wide)
        .listRowSeparator(.hidden)
        .accessibilityAddTraits(state.selection.selected.contains(row.id) ? .isSelected : [])
        .contextMenu {
            if isPad {
                IssueMenu(id: row.id, model: model) { router.open(.issue(row.id), from: pane) }
            } else {
                phoneMenu(row)
            }
        }
        .onAppear { more(after: row) }
    }

    /// A phone's long press: the issue and its quick properties.
    @ViewBuilder
    private func phoneMenu(_ row: IssueRowState) -> some View {
        Button(SharedWords.shared.rowOpen, systemImage: "arrow.up.right.square") { router.open(.issue(row.id), from: pane) }
        Divider()
        ForEach(ListLabelsKt.quickProperties, id: \.self) { property in
            Button(SharedWords.shared.propertyChange(property: property.title.lowercased()), systemImage: symbol(of: property)) {
                model.open(what: ListOverlayProperty(issueId: row.id, property: property, targets: [row.id]))
            }
        }
    }

    /// Picked rows and the keyboard's row are marked; the others lie on the canvas, as on a phone.
    @ViewBuilder
    private func background(of row: IssueRowState) -> some View {
        if isPad {
            marks(of: row)
        } else {
            Color.clear
        }
    }

    private func marks(of row: IssueRowState) -> some View {
        let picked = state.selection.selected.contains(row.id)
        let cursor = state.cursor == row.id
        // The TRK-228 prototype (v2, iPad): the selected fill on a 12 pt corner, and the keyboard's
        // row marked by a short accent bar at its leading edge.
        return RoundedRectangle(cornerRadius: 12)
            .fill(picked ? Palette.rowSelected : Color.clear)
            .overlay(alignment: .leading) {
                if cursor {
                    Capsule().fill(Palette.accent).frame(width: 2).padding(.vertical, 10).offset(x: -4)
                }
            }
            .padding(.horizontal, 8)
    }

    /// The registry's keys of a list's rows: the shared list's own (`IssueListViewModel.key`), then
    /// the menu's entries on the keyboard's row or what is selected. A new issue and the shortcuts
    /// are the window's (`Router.run`).
    private func answer(_ command: Shared.Command) -> Bool {
        switch onEnum(of: model.key(command: command)) {
        case .done: return true
        case .open(let open):
            router.open(.issue(open.issueId), from: pane)
            return true
        case .compose, .help: return false
        case .ignored: break
        }
        let at = state.cursor ?? state.order.first { state.selection.selected.contains($0) }
        guard let at, let action = IssueMenu.action(for: command) else { return false }
        IssueMenu.run(action, on: at, model: model) { router.open(.issue(at), from: pane) }
        return true
    }

    private func more(after row: IssueRowState) {
        guard state.hasMore, state.failure == nil else { return }
        // Asked of the shared state: reading `sections` here would copy every row across for
        // each row that appears.
        if state.nearEnd(id: row.id, within: Int32(prefetch)) { model.loadMore() }
    }

    /// Says that not everything is listed, and takes the filters off.
    @ViewBuilder
    private var narrowed: some View {
        let parts = state.narrows ? state.choice.filter.parts : 0
        if parts > 0 {
            HStack {
                Button(SharedWords.shared.listFilteredBy(count: parts)) {
                    model.open(what: ListOverlayFilter.shared)
                }
                .foregroundStyle(.secondary)
                Spacer()
                Button(SharedWords.shared.listClear) {
                    model.see(choice: ListChoice(view: state.choice.view, filter: .none))
                }
            }
            .buttonStyle(.borderless)
            .font(.subheadline)
            .listRowSeparator(.hidden)
            .listRowBackground(Color.clear)
        }
    }

    @ViewBuilder
    private var empty: some View {
        if state.sections.isEmpty {
            QuietScreen(title: emptyWords) {
                if state.failure != nil { Button(SharedWords.shared.listRetry) { model.refresh() } }
            }
            // The list under it is still pulled.
            .allowsHitTesting(state.failure != nil)
        }
    }

    private var emptyWords: String {
        if state.missing { return SharedWords.shared.listGone }
        if state.loading { return SharedWords.shared.listLoading }
        if let failure = state.failure { return failure.words }
        if state.narrows && !state.choice.filter.isEmpty { return SharedWords.shared.listNoMatch }
        return SharedWords.shared.listEmpty
    }
}

extension IssueFilter {
    /// The filter that narrows nothing.
    static var none: IssueFilter {
        IssueFilter(statuses: [], priorities: [], labelIds: [], projectIds: [], assigneeIds: [])
    }
}

/// The heading of a group of issues.
struct SectionHead: View {
    let name: String
    var add: (() -> Void)?

    var body: some View {
        HStack {
            Text(name).font(.subheadline).foregroundStyle(Palette.textTertiary)
            Spacer()
            if let add {
                Button(action: add) {
                    // The whole square takes the touch, without making the heading taller.
                    Image(systemName: "plus")
                        .frame(minWidth: 44, minHeight: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .foregroundStyle(Palette.textTertiary)
                .padding(.vertical, -6)
                .accessibilityLabel(SharedWords.shared.listNewIn(name: name))
            }
        }
        .textCase(nil)
    }
}

/// The issue row of a phone: priority and status beside the title's first line, the title over as
/// many lines as it may take, its identifier under it, and who has it. On the iPad, the desktop's
/// row: one line of priority, identifier, status, title and assignee.
struct IssueRowView: View {
    let row: IssueRowState
    var showAssignee = true
    @Environment(\.dynamicTypeSize) private var textSize
    @Environment(\.wide) private var wide
    /// A line of the title, so that the glyphs stand beside the first one at every text size.
    @ScaledMetric(relativeTo: .body) private var line: CGFloat = 22
    @ScaledMetric(relativeTo: .subheadline) private var identifierWidth: CGFloat = 72

    var body: some View {
        if wide && !textSize.isAccessibilitySize {
            dense
        } else {
            phone
        }
    }

    private var phone: some View {
        HStack(alignment: .top, spacing: 12) {
            PriorityGlyph(priority: row.priority).frame(height: line)
            StatusGlyph(kind: row.status, name: row.statusName).frame(height: line)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.title)
                    .lineLimit(textSize.isAccessibilitySize ? 3 : 2)
                    .foregroundStyle(.primary)
                // An issue the server has not numbered yet says so where its identifier will be.
                if row.waiting {
                    WaitingMark()
                } else if !row.identifier.isEmpty {
                    Text(row.identifier).font(.footnote.monospacedDigit()).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
            if showAssignee, let assignee = row.assignee { Avatar(person: assignee) }
        }
        .padding(.vertical, 2)
        .frame(minHeight: 32)
        .contentShape(Rectangle())
    }

    private var dense: some View {
        HStack(spacing: 10) {
            PriorityGlyph(priority: row.priority)
            Group {
                if row.waiting {
                    WaitingMark()
                } else {
                    Text(row.identifier).font(.subheadline.monospaced()).foregroundStyle(Palette.textTertiary)
                }
            }
            .lineLimit(1)
            // A column that a long identifier widens instead of being cut.
            .fixedSize(horizontal: true, vertical: false)
            .frame(minWidth: identifierWidth, alignment: .leading)
            StatusGlyph(kind: row.status, name: row.statusName)
            Text(row.title)
                .font(.body)
                .lineLimit(1)
                .foregroundStyle(.primary)
            Spacer(minLength: 0)
            if showAssignee, let assignee = row.assignee { Avatar(person: assignee, size: 20) }
        }
        // The TRK-228 prototype's iPad row: 44 pt, its insets taken off (`IssueLists.line`).
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

/// Ask again when the person pulls, and keep the spinner until the answer has come.
@MainActor
func pulled<State: AnyObject>(
    _ states: SkieSwiftStateFlow<State>,
    busy: KeyPath<State, Bool>,
    ask: () -> Void
) async {
    ask()
    // The state says it is busy a moment after it was asked.
    try? await Task.sleep(for: .milliseconds(300))
    for await state in states where !state[keyPath: busy] {
        return
    }
}
