import Charts
@preconcurrency import Shared
import SwiftUI

extension CycleSection: @retroactive Identifiable {
    public var id: String { phase.title }
}

private let cycleSymbol = "arrow.triangle.2.circlepath"

private func dates(of cycle: CycleSummary) -> String {
    "\(Times.shared.day(day: cycle.startsOn)) → \(Times.shared.day(day: cycle.endsOn))"
}

/// The cycles of the teams the person is in: the running ones, those to come, then the past.
struct CyclesScreen: View {
    @State private var owner = ScreenOwner()
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide
    @State private var planning = false

    var body: some View {
        let model = owner.models.cycles()
        Observed(model.state) { state in
            List {
                ForEach(state.sections) { section in
                    Section {
                        ForEach(section.cycles, id: \.id) { cycle in
                            line(cycle, in: state)
                        }
                    } header: {
                        Text(section.phase.title).textCase(nil)
                    }
                }
                if let failure = state.failure, !state.sections.isEmpty {
                    FailureRow(failure: failure) { model.refresh() }
                }
            }
            .canvasList()
            .overlay { empty(state, model) }
            .refreshable { model.refresh() }
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    if !wide { ComposeButton() }
                    if canPlan(state) {
                        Button(SharedWords.shared.cyclesNew, systemImage: "calendar.badge.plus") { planning = true }
                    }
                    Menu(SharedWords.shared.cyclesMore, systemImage: "ellipsis") {
                        Button(SharedWords.shared.cyclesRefresh, systemImage: "arrow.clockwise") { model.refresh() }
                    }
                }
            }
            .wideTitle(SharedWords.shared.navCycles, symbol: cycleSymbol, wide: wide)
        }
        .navigationTitle(SharedWords.shared.navCycles)
        .sheet(isPresented: $planning) { CycleForm(model: model) }
        .askingAgain { model.refresh() }
    }

    /// A cycle is of one of the person's teams, and follows those already known.
    private func canPlan(_ state: CyclesState) -> Bool {
        !state.teams.isEmpty && !state.loading
    }

    @ViewBuilder
    private func empty(_ state: CyclesState, _ model: CyclesViewModel) -> some View {
        if state.sections.isEmpty {
            if state.loading {
                QuietScreen(title: SharedWords.shared.cyclesLoading)
            } else if let failure = state.failure {
                QuietScreen(title: failure.words) {
                    Button(SharedWords.shared.cyclesRetry) { model.refresh() }
                }
            } else {
                QuietScreen(title: SharedWords.shared.cyclesNone) {
                    if canPlan(state) {
                        Button(SharedWords.shared.cyclesNew) { planning = true }
                    }
                }
            }
        }
    }

    private func line(_ cycle: CycleSummary, in state: CyclesState) -> some View {
        let total = cycle.progress.total
        let done = cycle.progress.done
        let counts: String = switch cycle.phase(today: state.today) {
        case .current:
            "\(SharedWords.shared.cyclesIssues(count: total)) · \(SharedWords.shared.cyclesDoneCount(count: done))"
        case .past: SharedWords.shared.cyclesDoneOf(done: done, total: total)
        case .upcoming: total == 0 ? SharedWords.shared.cyclesEmpty : SharedWords.shared.cyclesIssues(count: total)
        }
        let team = state.teams.count > 1 ? state.teams[cycle.teamId] : nil
        return Button {
            router.open(.cycle(cycle.id), from: pane)
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(cycle.title).foregroundStyle(.primary)
                    if let team {
                        Text(team).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer(minLength: 0)
                    Text("\(cycle.percentDone())%").font(.subheadline.monospacedDigit()).foregroundStyle(.secondary)
                }
                ProgressView(value: Double(cycle.percentDone()), total: 100)
                    .tint(Palette.accent)
                    .accessibilityHidden(true)
                Text("\(dates(of: cycle)) · \(counts)").font(.footnote).foregroundStyle(.secondary)
            }
            .padding(.vertical, 4)
            .contentShape(Rectangle())
            .pointerRow()
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }
}

/// One cycle: when it is, how far along, its scope chart and its issues.
struct CycleScreen: View {
    let id: String
    @State private var owner = ScreenOwner()
    @Environment(\.wide) private var wide
    @State private var editing = false
    /// What the menu was asked to do to the cycle, until it is confirmed: both move issues about.
    @State private var asked: Asked?

    private struct Asked {
        let words: String
        let action: () -> Void
    }

    var body: some View {
        let model = owner.models.cycles()
        let list = owner.models.cycleIssues(id: id)
        Observed(model.state) { state in
            Group {
                if let cycle = state.opened {
                    Observed(list.state) { listed in
                        issues(of: cycle, today: state.today, listed, list)
                            .toolbar { toolbar(cycle, state, model, list) }
                    }
                    .askingAgain { list.shown() }
                } else if state.loading {
                    QuietScreen(title: SharedWords.shared.cyclesLoadingOne)
                } else if let failure = state.failure {
                    QuietScreen(title: failure.words) {
                        Button(SharedWords.shared.cyclesRetry) { model.refresh() }
                    }
                } else {
                    QuietScreen(title: SharedWords.shared.cyclesNotFound)
                }
            }
            .navigationTitle(state.opened?.title ?? "")
            .wideTitle(state.opened?.title ?? "", symbol: cycleSymbol, wide: wide)
        }
        .navigationBarTitleDisplayMode(.large)
        .onAppear { model.show(cycleId: id) }
        .sheet(isPresented: $editing) {
            if let cycle = model.state.value.opened {
                CycleForm(model: model, editing: cycle)
            }
        }
        // Asked on the page: the menu has closed by the time it could ask.
        .alert(asked?.words ?? "", isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } })) {
            Button(asked?.words ?? "") { asked?.action() }
            Button(SharedWords.shared.viewCancel, role: .cancel) {}
        }
        .askingAgain { model.refresh() }
    }

    /// The list of the cycle's issues, under what the page says of the cycle.
    @ViewBuilder
    private func issues(
        of cycle: CycleSummary,
        today: Int64,
        _ listed: IssueListState,
        _ list: IssueListViewModel
    ) -> some View {
        // A list with nothing in it writes its own words over the page: an empty cycle has its own,
        // and a list a filter emptied keeps only the dates above them.
        if cycle.progress.total == 0 && listed.sections.isEmpty && !listed.loading && listed.failure == nil {
            List {
                head(cycle, today: today)
                Text(SharedWords.shared.cyclesNoIssues)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity)
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
            }
            .canvasList()
        } else {
            IssueList(state: listed, model: list, assignees: true) {
                head(cycle, today: today, figures: !listed.sections.isEmpty)
            }
        }
    }

    private func head(_ cycle: CycleSummary, today: Int64, figures: Bool = true) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 6) {
                Image(systemName: "calendar").accessibilityHidden(true)
                Text("\(dates(of: cycle)) · \(cycle.timing(today: today))")
            }
            .font(.subheadline)
                .foregroundStyle(.secondary)
            if !cycle.description_.isEmpty {
                Text(cycle.description_).font(.subheadline)
            }
            if figures {
                CycleStats(cycle: cycle, today: today)
                CycleChart(cycle: cycle, today: today, owner: owner)
            }
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    @ToolbarContentBuilder
    private func toolbar(
        _ cycle: CycleSummary,
        _ state: CyclesState,
        _ model: CyclesViewModel,
        _ list: IssueListViewModel
    ) -> some ToolbarContent {
        let phase = cycle.phase(today: state.today)
        ToolbarItemGroup(placement: .topBarTrailing) {
            if !wide { ComposeButton() }
            Menu(SharedWords.shared.cyclesMore, systemImage: "ellipsis") {
                Section {
                    Button(SharedWords.shared.cyclesEdit, systemImage: "pencil") { editing = true }
                    if phase == .upcoming {
                        Button(SharedWords.shared.cyclesStartNow, systemImage: "play") {
                            asked = Asked(words: SharedWords.shared.cyclesStartNow) { model.start(cycleId: cycle.id) }
                        }
                        .disabled(state.busy)
                    } else if cycle.progress.done < cycle.progress.total {
                        Button(SharedWords.shared.cyclesRollOver, systemImage: "arrow.uturn.forward") {
                            asked = Asked(words: SharedWords.shared.cyclesRollOver) { model.rollOver(cycleId: cycle.id) }
                        }
                        .disabled(state.busy)
                    }
                }
                Button(SharedWords.shared.cyclesDisplay, systemImage: "slider.horizontal.3") {
                    list.open(what: ListOverlayDisplay.shared)
                }
                Button(SharedWords.shared.cyclesFilter, systemImage: "line.3.horizontal.decrease") {
                    list.open(what: ListOverlayFilter.shared)
                }
                Button(SharedWords.shared.cyclesRefresh, systemImage: "arrow.clockwise") {
                    model.refresh()
                    list.refresh()
                }
            }
        }
    }
}

/// The four figures of a cycle: two by two on a phone, a row where there is room.
private struct CycleStats: View {
    let cycle: CycleSummary
    let today: Int64

    var body: some View {
        let total = cycle.progress.total
        let done = cycle.progress.done
        let left = cycle.daysLeft(today: today)
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) { first(total); second(total, done, left) }
            Grid(horizontalSpacing: 8, verticalSpacing: 8) {
                GridRow { first(total) }
                GridRow { second(total, done, left) }
            }
        }
    }

    @ViewBuilder
    private func first(_ total: Int32) -> some View {
        stat(SharedWords.shared.cyclesScope, total, SharedWords.shared.cyclesPoints(count: cycle.points.total))
        stat(SharedWords.shared.cyclesStarted, cycle.started, share(cycle.started, total))
    }

    @ViewBuilder
    private func second(_ total: Int32, _ done: Int32, _ left: Int64) -> some View {
        stat(SharedWords.shared.cyclesDone, done, share(done, total))
        stat(
            SharedWords.shared.cyclesRemaining,
            total - done,
            left > 0
                ? SharedWords.shared.cyclesDaysLeft(count: Int32(left))
                : SharedWords.shared.cyclesPoints(count: cycle.points.total - cycle.points.done)
        )
    }

    private func share(_ part: Int32, _ whole: Int32) -> String {
        SharedWords.shared.cyclesOfScope(percent: whole == 0 ? 0 : part * 100 / whole)
    }

    private func stat(_ name: String, _ value: Int32, _ note: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).font(.caption).foregroundStyle(.secondary)
            Text("\(value)").font(.title2.weight(.semibold).monospacedDigit())
            Text(note).font(.caption).foregroundStyle(.secondary).lineLimit(2)
        }
        .frame(minWidth: 108, maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(10)
        .background(Palette.control, in: RoundedRectangle(cornerRadius: 12))
        .accessibilityElement(children: .combine)
    }
}

/// How the cycle's issues grew and how many were finished or started, day by day. The days come
/// from the server's account of each; without it, from when the issues were made and finished.
private struct CycleChart: View {
    let cycle: CycleSummary
    let today: Int64
    let owner: ScreenOwner

    /// The server's days of the cycle; empty until they arrive.
    @State private var days: [ProgressDay] = []

    var body: some View {
        let course = owner.models.cycleCourse()
        let figures = owner.models.insights()
        Observed(figures.state) { counted in
            let known = series(counted)
            if known == nil && !counted.loading && counted.failure != nil {
                VStack(spacing: 8) {
                    Text(SharedWords.shared.cyclesChartFailed).font(.subheadline).foregroundStyle(.secondary)
                    Button(SharedWords.shared.cyclesRetry) {
                        figures.refresh()
                        course.about(cycleId: cycle.id)
                    }
                    .buttonStyle(.borderless)
                    .frame(minHeight: 44)
                }
                .frame(maxWidth: .infinity, minHeight: 180)
            } else {
                chart(known)
            }
        }
        // The days of a cycle moved or started are not those it had.
        .task(id: "\(cycle.id) \(cycle.startsOn) \(cycle.endsOn)") {
            course.about(cycleId: cycle.id)
            figures.about(query: BridgeKt.issuesOf(cycleId: cycle.id))
            for await now in course.state { days = now }
        }
    }

    private func series(_ counted: InsightsState) -> ScopeSeries? {
        if let known = CycleFiguresKt.progressSeries(cycle: cycle, days: days, today: today) { return known }
        guard let insights = counted.insights else { return nil }
        return CycleFiguresKt.scopeSeries(cycle: cycle, trend: insights.trend, unit: insights.unit, today: today)
    }

    private struct Point: Identifiable {
        let line: String
        let day: Int
        let count: Int
        var id: String { "\(line).\(day)" }
    }

    @ViewBuilder
    private func chart(_ series: ScopeSeries?) -> some View {
        if let series {
            let scope = SharedWords.shared.cyclesScope
            let started = SharedWords.shared.cyclesStarted
            let done = SharedWords.shared.cyclesDone
            let lines = [(scope, series.scope), (started, series.started), (done, series.completed)]
                .filter { !$0.1.isEmpty }
            let points = lines.flatMap { line, counts in
                counts.enumerated().map { Point(line: line, day: $0.offset, count: $0.element.intValue) }
            }
            let last = max(series.scope.count - 1, 1)
            VStack(spacing: 4) {
                Chart {
                    ForEach(points) { point in
                        LineMark(x: .value("day", point.day), y: .value("count", point.count))
                            .foregroundStyle(by: .value("line", point.line))
                            .interpolationMethod(point.line == scope ? .stepEnd : .linear)
                    }
                    // A single day known is a point, which a line does not draw.
                    ForEach(points.filter { point in points.filter { $0.line == point.line }.count == 1 }) { point in
                        PointMark(x: .value("day", point.day), y: .value("count", point.count))
                            .foregroundStyle(by: .value("line", point.line))
                    }
                    if let today = series.today?.intValue {
                        RuleMark(x: .value("day", today))
                            .foregroundStyle(Color.secondary.opacity(0.5))
                            .lineStyle(StrokeStyle(lineWidth: 1, dash: [4, 4]))
                    }
                }
                .chartForegroundStyleScale(
                    domain: lines.map(\.0),
                    range: lines.map { line, _ in
                        line == scope ? Color.secondary : line == started ? Palette.warn : Palette.accent
                    }
                )
                .chartXScale(domain: 0...last)
                .chartXAxis(.hidden)
                .chartLegend(position: .bottom, alignment: .leading)
                .frame(height: 180)
                .accessibilityLabel(SharedWords.shared.cyclesChart(name: cycle.title))
                HStack {
                    Text(Times.shared.day(day: cycle.startsOn))
                    Spacer()
                    Text(Times.shared.day(day: cycle.endsOn))
                }
                .font(.caption)
                .foregroundStyle(.secondary)
            }
        } else {
            ProgressView()
                .frame(maxWidth: .infinity, minHeight: 180)
                .accessibilityLabel(SharedWords.shared.cyclesChartLoading)
        }
    }
}
