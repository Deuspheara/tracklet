/// The iPad's board of a list: a column for each of its headings, side by side and scrolled
/// across, and in each the cards of its issues. With lanes, a band for each lane crosses all the
/// columns. A card is dragged to another column or another place in its own. The columns, the
/// lanes and what a move does are the shared ones, as on Android (`Board.kt`).

@preconcurrency import Shared
import SwiftUI
import UniformTypeIdentifiers

private let columnWidth: CGFloat = 296
private let stripWidth: CGFloat = 48
private let gap: CGFloat = 10

/// A card being dragged, which no other app is offered (`project.yml` declares it).
private let cardType = UTType(exportedAs: "app.tavren.tracklet.card")

/// Where the dragged card would land: a column, and a place among its other cards.
private struct Slot: Equatable {
    let column: String
    let index: Int
}

struct IssueBoard<Top: View>: View {
    let state: IssueListState
    let model: IssueListViewModel
    let assignees: Bool
    let open: (String) -> Void
    @ViewBuilder var top: Top
    @Environment(Router.self) private var router
    /// By the headings' keys, so that it survives a refresh.
    @State private var folded: Set<String> = []
    @State private var hidden: Set<String> = []
    /// The card last picked up.
    @State private var carried: String?
    @State private var over: Slot?

    private var shown: [BoardColumn] {
        state.columns.filter { !hidden.contains($0.key) }
    }

    var body: some View {
        let lanes = BoardKt.boardLanes(columns: shown, by: state.choice.view.lanes)
        VStack(spacing: 0) {
            top
            notices
            ScrollViewReader { scroller in
                ScrollView(.horizontal) {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack(alignment: .top, spacing: gap) {
                            ForEach(shown, id: \.key) { head($0) }
                        }
                        if lanes.isEmpty {
                            HStack(alignment: .top, spacing: gap) {
                                ForEach(shown, id: \.key) { cards($0) }
                            }
                        } else {
                            banded(lanes)
                        }
                    }
                    .padding(.horizontal, 16)
                }
                // The keyboard's card stays in sight.
                .onChange(of: state.cursor) { _, cursor in
                    if let cursor { withAnimation { scroller.scrollTo(cursor) } }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Palette.canvas)
    }

    /// What is not on the board: issues not loaded yet, a failure, columns taken off.
    @ViewBuilder
    private var notices: some View {
        if state.failure != nil || state.hasMore || !hidden.isEmpty {
            HStack(spacing: 12) {
                if let failure = state.failure {
                    Text(failure.words).foregroundStyle(Palette.danger)
                    Button(SharedWords.shared.listRetry) { model.refresh() }
                } else if state.hasMore {
                    Text(SharedWords.shared.boardNotAll).foregroundStyle(Palette.textTertiary)
                    Button(state.loadingMore ? SharedWords.shared.boardLoading : SharedWords.shared.boardLoadMore) { model.loadMore() }
                        .disabled(state.loadingMore)
                }
                if !hidden.isEmpty {
                    Button(SharedWords.shared.boardHidden(count: Int32(hidden.count))) {
                        hidden = []
                    }
                }
                Spacer(minLength: 0)
            }
            .font(.subheadline)
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
    }

    /// The top of a column: what its issues share, how many there are, a new issue and its menu.
    @ViewBuilder
    private func head(_ column: BoardColumn) -> some View {
        let count = column.rows.count
        if folded.contains(column.key) {
            Button {
                folded.remove(column.key)
            } label: {
                VStack(spacing: 4) {
                    Image(systemName: "chevron.right")
                    Text("\(count)").font(.caption).foregroundStyle(Palette.textTertiary)
                }
                .frame(width: stripWidth)
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(SharedWords.shared.boardShow(name: column.name, count: count))
        } else {
            HStack(spacing: 8) {
                mark(of: column)
                Text(column.name)
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                Text("\(count)").font(.caption).foregroundStyle(Palette.textTertiary)
                Spacer(minLength: 0)
                Button { router.compose() } label: { glyph("plus") }
                    .accessibilityLabel(SharedWords.shared.listNewIn(name: column.name))
                Menu {
                    Button(SharedWords.shared.boardFoldColumn, systemImage: "arrow.right.and.line.vertical.and.arrow.left") {
                        folded.insert(column.key)
                    }
                    Button(SharedWords.shared.boardHideColumn, systemImage: "eye.slash") { hidden.insert(column.key) }
                } label: {
                    glyph("ellipsis")
                }
                .accessibilityLabel(SharedWords.shared.boardOptions(name: column.name))
            }
            .buttonStyle(.plain)
            .padding(.leading, 12)
            .frame(width: columnWidth)
            .frame(minHeight: 44)
        }
    }

    private func glyph(_ name: String) -> some View {
        Image(systemName: name)
            .foregroundStyle(Palette.textTertiary)
            .frame(width: 40, height: 44)
            .contentShape(Rectangle())
    }

    @ViewBuilder
    private func mark(of column: BoardColumn) -> some View {
        if let first = column.rows.first {
            switch state.choice.view.grouping {
            case .status: StatusGlyph(kind: first.status, name: first.statusName)
            case .priority: PriorityGlyph(priority: first.priority)
            case .assignee:
                if let assignee = first.assignee { Avatar(person: assignee, size: 20) }
            default: EmptyView()
            }
        }
    }

    /// The cards of one column, which scrolls by itself, and takes the card dropped on it.
    @ViewBuilder
    private func cards(_ column: BoardColumn) -> some View {
        if folded.contains(column.key) {
            Color.clear.frame(width: stripWidth)
        } else {
            DropColumn(column: column, carried: $carried, over: $over) { move in
                model.moveCard(move: move)
            } content: { frames in
                let others = column.rows.filter { $0.id != carried }
                let before = over?.column == column.key ? over?.index : nil
                ForEach(column.rows) { row in
                    card(row, carries: true)
                        .overlay(alignment: .top) {
                            if let before, before < others.count, others[before].id == row.id { line(at: -5) }
                        }
                        .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(column.key)) } action: {
                            frames.wrappedValue[row.id] = $0
                        }
                }
                if let before, before >= others.count { line(at: 0) }
            }
        }
    }

    /// Where the dragged card will land.
    private func line(at offset: CGFloat) -> some View {
        Capsule().fill(Palette.accent).frame(height: 3).offset(y: offset)
    }

    /// The bands of a board with lanes: a heading, and the cards of each column in it. A lane's
    /// cards are read, not moved: dragging is by columns, as on Android.
    private func banded(_ lanes: [BoardLane]) -> some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 12) {
                ForEach(lanes, id: \.name) { lane in
                    HStack(spacing: 8) {
                        Text(lane.name).font(.subheadline.weight(.semibold))
                        Text("\(lane.count)").font(.caption).foregroundStyle(Palette.textTertiary)
                    }
                    .padding(.horizontal, 12)
                    .frame(minHeight: 36)
                    .background(Palette.groupHeader, in: RoundedRectangle(cornerRadius: 8))
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(.isHeader)
                    HStack(alignment: .top, spacing: gap) {
                        ForEach(Array(shown.enumerated()), id: \.element.key) { at, column in
                            let shut = folded.contains(column.key)
                            VStack(spacing: 8) {
                                if !shut {
                                    ForEach(lane.cells[at]) { card($0, carries: false) }
                                }
                            }
                            .frame(width: shut ? stripWidth : columnWidth)
                        }
                    }
                }
            }
            .padding(.bottom, 24)
        }
        .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
    }

    @ViewBuilder
    private func card(_ row: IssueRowState, carries: Bool) -> some View {
        let button = Button {
            // Shift or Command with a click picks, as in the list; a plain click opens.
            if !model.click(id: row.id, shift: HeldKeys.shift, primary: HeldKeys.command) {
                open(row.id)
            }
        } label: {
            CardFace(
                row: row,
                assignees: assignees,
                picked: state.selection.selected.contains(row.id),
                cursor: state.cursor == row.id
            )
        }
        .buttonStyle(.plain)
        .hoverEffect(.lift)
        .accessibilityAddTraits(state.selection.selected.contains(row.id) ? .isSelected : [])
        .contextMenu { IssueMenu(id: row.id, model: model) { open(row.id) } }
        .id(row.id)
        if carries {
            button.onDrag {
                carried = row.id
                let item = NSItemProvider()
                item.registerDataRepresentation(forTypeIdentifier: cardType.identifier, visibility: .ownProcess) {
                    $0(Data(row.id.utf8), nil)
                    return nil
                }
                return item
            }
        } else {
            button
        }
    }
}

/// A column that scrolls and takes a dropped card: it knows where its cards are, and so which
/// place among them the finger is over.
private struct DropColumn<Content: View>: View {
    let column: BoardColumn
    @Binding var carried: String?
    @Binding var over: Slot?
    let move: (CardMove) -> Void
    @ViewBuilder var content: (Binding<[String: CGRect]>) -> Content
    @State private var frames: [String: CGRect] = [:]

    var body: some View {
        ScrollView(.vertical) {
            VStack(spacing: 8) {
                content($frames)
            }
            .padding(8)
            .frame(maxWidth: .infinity)
        }
        .frame(width: columnWidth)
        .background(Palette.groupHeader.opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
        // The empty foot of the column takes a card too.
        .contentShape(Rectangle())
        .coordinateSpace(.named(column.key))
        .onDrop(of: [cardType], delegate: Drop(column: column, frames: frames, carried: $carried, over: $over, move: move))
    }

    private struct Drop: DropDelegate {
        let column: BoardColumn
        let frames: [String: CGRect]
        @Binding var carried: String?
        @Binding var over: Slot?
        let move: (CardMove) -> Void

        private func slot(_ info: DropInfo) -> Slot {
            let others = column.rows.filter { $0.id != carried }
            let index = others.count { (frames[$0.id]?.midY ?? .infinity) < info.location.y }
            return Slot(column: column.key, index: index)
        }

        func validateDrop(info: DropInfo) -> Bool { carried != nil }

        func dropUpdated(info: DropInfo) -> DropProposal? {
            let now = slot(info)
            if over != now { over = now }
            return DropProposal(operation: .move)
        }

        func dropExited(info: DropInfo) {
            if over?.column == column.key { over = nil }
        }

        func performDrop(info: DropInfo) -> Bool {
            guard let id = carried else { return false }
            let target = slot(info)
            over = nil
            carried = nil
            // Put back where it was: nothing to do.
            if column.rows.firstIndex(where: { $0.id == id }) == target.index { return true }
            move(CardMove(issueId: id, column: column.key, index: Int32(target.index)))
            return true
        }
    }
}

/// What a card says: who it is, what it says and where it stands.
private struct CardFace: View {
    let row: IssueRowState
    let assignees: Bool
    let picked: Bool
    let cursor: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                if row.waiting {
                    WaitingMark()
                } else {
                    Text(row.identifier).font(.caption.monospaced()).foregroundStyle(Palette.textTertiary)
                }
                Spacer(minLength: 0)
                if assignees, let assignee = row.assignee { Avatar(person: assignee, size: 20) }
            }
            Text(row.title)
                .font(.subheadline)
                .lineLimit(3)
                .multilineTextAlignment(.leading)
                .foregroundStyle(Palette.text)
            HStack(spacing: 8) {
                PriorityGlyph(priority: row.priority)
                StatusGlyph(kind: row.status, name: row.statusName)
                if let project = row.project {
                    Text(project.name).font(.caption).lineLimit(1).foregroundStyle(Palette.textTertiary)
                }
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(picked ? Palette.rowSelected : Palette.card, in: RoundedRectangle(cornerRadius: 8))
        .overlay {
            RoundedRectangle(cornerRadius: 8).strokeBorder(cursor ? Palette.borderFocus : Palette.borderSubtle)
        }
        .contentShape(RoundedRectangle(cornerRadius: 8))
        .contentShape(.hoverEffect, RoundedRectangle(cornerRadius: 8))
    }
}
