/// Lists of issues: one's own, a team's, a saved view's, and the rows of each.

@preconcurrency import Shared
import SwiftUI

/// How many rows from the end the next page is asked for.
private let prefetch = 20

/// One's own issues: assigned, created or subscribed to.
struct MyIssuesScreen: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.myIssues()
        Observed(model.state) { state in
            IssueList(state: state, model: model, assignees: state.filter != .assigned) {
                Picker("List", selection: Binding(get: { state.filter }, set: { model.choose(list: $0) })) {
                    ForEach(MyIssuesFilter.allCases, id: \.self) { list in
                        Text(list.name.capitalized).tag(list)
                    }
                }
                .pickerStyle(.segmented)
                .listRowSeparator(.hidden)
                .listRowBackground(Color.clear)
            }
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    ComposeButton()
                    Menu("More options", systemImage: "ellipsis") {
                        Button("Display options", systemImage: "slider.horizontal.3") {
                            model.open(what: ListOverlayDisplay.shared)
                        }
                        Button("Filter", systemImage: "line.3.horizontal.decrease") {
                            model.open(what: ListOverlayFilter.shared)
                        }
                        Button("Refresh", systemImage: "arrow.clockwise") { model.refresh() }
                    }
                }
            }
        }
        .navigationTitle("My issues")
        .askingAgain { model.shown() }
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
                    ToolbarItemGroup(placement: .topBarTrailing) {
                        ComposeButton()
                        Menu("More options", systemImage: "ellipsis") {
                            Button("Display options", systemImage: "slider.horizontal.3") {
                                model.open(what: ListOverlayDisplay.shared)
                            }
                            if state.narrows {
                                Button("Filter", systemImage: "line.3.horizontal.decrease") {
                                    model.open(what: ListOverlayFilter.shared)
                                }
                            }
                            Button(
                                state.favorite ? "Remove from favorites" : "Favorite \(noun)",
                                systemImage: state.favorite ? "star.slash" : "star"
                            ) { model.toggleFavorite() }
                            Button("Refresh", systemImage: "arrow.clockwise") { model.refresh() }
                        }
                    }
                }
        }
        .navigationBarTitleDisplayMode(.large)
        .askingAgain { model.shown() }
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

    var body: some View {
        List {
            top
            narrowed
            ForEach(state.sections) { section in
                Section {
                    ForEach(section.rows) { row in
                        line(row)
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
                    .accessibilityLabel("Loading more issues")
            }
        }
        .canvasList()
        // The headings stand close to their rows.
        .listSectionSpacing(0)
        .overlay { empty }
        .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
        .sheet(isPresented: overlayShown) {
            ListSheet(state: state, model: model)
        }
    }

    private var overlayShown: Binding<Bool> {
        Binding(get: { state.overlay != nil }, set: { if !$0 { model.close() } })
    }

    private func line(_ row: IssueRowState) -> some View {
        Button {
            router.open(.issue(row.id), from: pane)
        } label: {
            IssueRowView(row: row, showAssignee: assignees)
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
        .contextMenu {
            Button("Open issue", systemImage: "arrow.up.right.square") { router.open(.issue(row.id), from: pane) }
            Divider()
            ForEach(ListLabelsKt.quickProperties, id: \.self) { property in
                Button("Change \(property.title.lowercased())", systemImage: symbol(of: property)) {
                    model.open(what: ListOverlayProperty(issueId: row.id, property: property))
                }
            }
        }
        .onAppear { more(after: row) }
    }

    private func more(after row: IssueRowState) {
        guard state.hasMore, state.failure == nil else { return }
        let near = state.sections.flatMap(\.rows).suffix(prefetch)
        if near.contains(where: { $0.id == row.id }) { model.loadMore() }
    }

    /// Says that not everything is listed, and takes the filters off.
    @ViewBuilder
    private var narrowed: some View {
        let parts = state.narrows ? state.choice.filter.parts : 0
        if parts > 0 {
            HStack {
                Button(parts == 1 ? "Filtered by 1 property" : "Filtered by \(parts) properties") {
                    model.open(what: ListOverlayFilter.shared)
                }
                .foregroundStyle(.secondary)
                Spacer()
                Button("Clear") {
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
                if state.failure != nil { Button("Try again") { model.refresh() } }
            }
            // The list under it is still pulled.
            .allowsHitTesting(state.failure != nil)
        }
    }

    private var emptyWords: String {
        if state.missing { return "This view is no longer here" }
        if state.loading { return "Loading issues…" }
        if let failure = state.failure { return failure.words }
        if state.narrows && !state.choice.filter.isEmpty { return "No issues match these filters" }
        return "No issues"
    }
}

extension IssueFilter {
    /// The filter that narrows nothing.
    static var none: IssueFilter {
        IssueFilter(statuses: [], priorities: [], labelIds: [], projectIds: [])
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
                .accessibilityLabel("New issue in \(name)")
            }
        }
        .textCase(nil)
    }
}

/// The issue row of a phone: priority and status beside the title's first line, the title over as
/// many lines as it may take, its identifier under it, and who has it.
struct IssueRowView: View {
    let row: IssueRowState
    var showAssignee = true
    @Environment(\.dynamicTypeSize) private var textSize
    /// A line of the title, so that the glyphs stand beside the first one at every text size.
    @ScaledMetric(relativeTo: .body) private var line: CGFloat = 22

    var body: some View {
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
