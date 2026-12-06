@preconcurrency import Shared
import SwiftUI

/// The inbox: who, what and when. A swipe deletes or marks as read; a long press snoozes.
struct InboxScreen: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.inbox()
        Observed(model.state) { state in
            InboxList(state: state, model: model)
        }
        .navigationTitle("Inbox")
        .askingAgain { model.shown() }
    }
}

private struct InboxList: View {
    let state: InboxState
    let model: InboxViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide
    /// The keyboard's row: the inbox keeps no selection of its own.
    @State private var cursor: String?

    var body: some View {
        ScrollViewReader { scroller in
            rows.onChange(of: cursor) { _, cursor in
                if let cursor { withAnimation { scroller.scrollTo(cursor) } }
            }
        }
        .answeringKeys([.inbox, .rows], run: answer)
    }

    private var rows: some View {
        List {
            if state.offersPush { pushOffer }
            ForEach(state.rows, id: \.notice.id) { row in
                line(row).id(row.notice.id)
            }
            if state.filteredOut > 0 { filteredOut }
            if let failure = state.failure, !state.rows.isEmpty {
                FailureRow(failure: failure) { model.refresh() }
            }
        }
        .canvasList()
        .overlay { empty }
        .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
        .toolbar {
            if wide {
                // The iPad's: the filter and the rest in one glass capsule, as the desktop's inbox.
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button(
                        state.view.kinds.isEmpty ? "Filter" : "Filter, on",
                        systemImage: state.view.kinds.isEmpty
                            ? "line.3.horizontal.decrease" : "line.3.horizontal.decrease.circle.fill"
                    ) { model.filter(open: true) }
                    menu
                }
            } else {
                // While some are left out, the way back to the filter is in sight.
                if !state.view.kinds.isEmpty {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Filter, on", systemImage: "line.3.horizontal.decrease.circle.fill") {
                            model.filter(open: true)
                        }
                    }
                }
                ToolbarItemGroup(placement: .topBarTrailing) {
                    ComposeButton()
                    menu
                }
            }
        }
        .wideTitle("Inbox", symbol: "tray", wide: wide)
        .sheet(isPresented: Binding(get: { state.filtering }, set: { if !$0 { model.filter(open: false) } })) {
            KindsSheet(view: state.view, model: model)
        }
        .sheet(isPresented: Binding(get: { state.acting != nil }, set: { if !$0 { model.actOn(row: nil) } })) {
            if let row = state.acting {
                NoticeSheet(row: row, model: model)
            }
        }
    }

    private var menu: some View {
        Menu("More options", systemImage: "ellipsis") {
            Button("Filter", systemImage: "line.3.horizontal.decrease") { model.filter(open: true) }
            Section {
                Toggle("Show snoozed", isOn: choice(\.showSnoozed) { view(showSnoozed: $0) })
                Toggle("Show read", isOn: choice(\.showRead) { view(showRead: $0) })
                Toggle("Show unread first", isOn: choice(\.unreadFirst) { view(unreadFirst: $0) })
            }
            Section {
                Button("Mark all as read", systemImage: "checkmark.circle") { model.readAll() }
                Button("Refresh", systemImage: "arrow.clockwise") { model.refresh() }
            }
        }
    }

    private func choice(
        _ path: KeyPath<Shared.InboxView, Bool>,
        _ change: @escaping (Bool) -> Shared.InboxView
    ) -> Binding<Bool> {
        Binding(get: { state.view[keyPath: path] }, set: { model.choose(view: change($0)) })
    }

    private func view(
        showRead: Bool? = nil,
        showSnoozed: Bool? = nil,
        unreadFirst: Bool? = nil
    ) -> Shared.InboxView {
        Shared.InboxView(
            showRead: showRead ?? state.view.showRead,
            showSnoozed: showSnoozed ?? state.view.showSnoozed,
            unreadFirst: unreadFirst ?? state.view.unreadFirst,
            kinds: state.view.kinds
        )
    }

    private func line(_ row: NoticeRow) -> some View {
        Button {
            open(row)
        } label: {
            NoticeLine(row: row).pointerRow()
        }
        .listRowBackground(
            // The keyboard's row, as in issue lists: a short accent bar at its leading edge.
            Color.clear.overlay(alignment: .leading) {
                if isPad && cursor == row.notice.id {
                    Capsule().fill(Palette.accent).frame(width: 2).padding(.vertical, 10).offset(x: 4)
                }
            }
        )
        .listRowSeparator(.hidden)
        .swipeActions(edge: .trailing) {
            Button("Delete", systemImage: "trash", role: .destructive) { model.archive(row: row) }
            Button("Snooze", systemImage: "clock") { model.actOn(row: row) }
                .tint(Palette.warn)
        }
        .swipeActions(edge: .leading) {
            Button(
                row.notice.read ? "Mark as unread" : "Mark as read",
                systemImage: row.notice.read ? "envelope.badge" : "envelope.open"
            ) { model.setRead(row: row, read: !row.notice.read) }
            .tint(Palette.accent)
        }
        .contextMenu {
            Button(
                row.notice.read ? "Mark as unread" : "Mark as read",
                systemImage: row.notice.read ? "envelope.badge" : "envelope.open"
            ) { model.setRead(row: row, read: !row.notice.read) }
            if row.notice.snoozedUntil != nil {
                Button("Unsnooze", systemImage: "bell") { model.unsnooze(row: row) }
            }
            Menu(row.notice.snoozedUntil == nil ? "Snooze" : "Snooze again", systemImage: "clock") {
                ForEach(Times.shared.snoozes(), id: \.name) { choice in
                    Button("\(choice.name), \(Times.shared.moment(at: choice.at))") {
                        model.snooze(row: row, until: choice.at)
                    }
                }
            }
            Button("Delete notification", systemImage: "trash", role: .destructive) { model.archive(row: row) }
        }
    }

    private func open(_ row: NoticeRow) {
        model.opened(row: row)
        // One that is about no issue has nothing to show but what can be done with it.
        if let issue = row.notice.issue {
            router.open(.issue(issue.id), from: pane)
        } else {
            model.actOn(row: row)
        }
    }

    /// The registry's keys of the inbox, on the keyboard's row.
    private func answer(_ command: Shared.Command) -> Bool {
        let ids = state.rows.map(\.notice.id)
        switch command {
        case .selectNext, .selectPrevious:
            let delta = command == .selectNext ? 1 : -1
            let at = cursor.flatMap { ids.firstIndex(of: $0) }
            cursor = at.map { ids[min(max($0 + delta, 0), ids.count - 1)] } ?? ids.first
            return cursor != nil
        default:
            break
        }
        guard let row = state.rows.first(where: { $0.notice.id == cursor }) else { return false }
        switch command {
        case .openIssue: open(row)
        case .inboxToggleUnread: model.setRead(row: row, read: !row.notice.read)
        case .inboxSnooze: model.actOn(row: row)
        case .archive, .deleteIssue: model.archive(row: row)
        case .clearSelection: cursor = nil
        default: return false
        }
        return true
    }

    private var pushOffer: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Get a notification when something needs you").fontWeight(.medium)
            Text("Assignments, mentions and replies, as they happen.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
            HStack(spacing: 16) {
                Button("Turn on notifications") { model.turnOnPush() }.buttonStyle(.borderedProminent)
                Button("Not now") { model.declinePush() }.buttonStyle(.borderless)
            }
        }
        .padding(16)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: 16))
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    private var filteredOut: some View {
        VStack(spacing: 8) {
            Text(
                state.filteredOut == 1
                    ? "1 notification hidden by filters"
                    : "\(state.filteredOut) notifications hidden by filters"
            )
            .font(.footnote)
            .foregroundStyle(.secondary)
            Button("Clear filters") { model.choose(view: view(kinds: [])) }.buttonStyle(.bordered)
        }
        .frame(maxWidth: .infinity)
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    private func view(kinds: Set<NoticeKind>) -> Shared.InboxView {
        Shared.InboxView(
            showRead: state.view.showRead,
            showSnoozed: state.view.showSnoozed,
            unreadFirst: state.view.unreadFirst,
            kinds: kinds
        )
    }

    @ViewBuilder
    private var empty: some View {
        if state.rows.isEmpty && state.filteredOut == 0 {
            QuietScreen(
                title: emptyWords,
                symbol: !state.loading && state.failure == nil ? "tray" : nil
            ) {
                if state.failure != nil { Button("Try again") { model.refresh() } }
            }
            .allowsHitTesting(state.failure != nil)
        }
    }

    private var emptyWords: String {
        if state.loading { return "Loading…" }
        if let failure = state.failure { return failure.words }
        return state.view.showRead ? "No notifications" : "No unread notifications"
    }
}

private func symbol(of kind: NoticeKind) -> String {
    switch kind {
    case .assigned: "person.crop.circle"
    case .mentioned: "at"
    case .status: "circle.lefthalf.filled"
    case .comment: "text.bubble"
    case .reminder: "bell"
    case .reaction: "face.smiling"
    case .document: "doc.text"
    case .other: "ellipsis"
    }
}

private struct NoticeLine: View {
    let row: NoticeRow
    @Environment(\.dynamicTypeSize) private var textSize
    /// The iPad's denser line, as the desktop's inbox: one line of title, one of reason.
    @Environment(\.wide) private var wide

    var body: some View {
        let dense = wide && !textSize.isAccessibilitySize
        HStack(spacing: dense ? 10 : 12) {
            sender(size: dense ? 28 : 40).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    if !row.notice.read {
                        Circle().fill(Palette.accent).frame(width: 8, height: 8).accessibilityLabel("Unread")
                    }
                    Text(row.heading)
                        .font(dense ? .subheadline : .body)
                        .fontWeight(row.notice.read ? .regular : .medium)
                        .foregroundStyle(row.notice.read ? .secondary : .primary)
                        .lineLimit(dense ? 1 : textSize.isAccessibilitySize ? 3 : 2)
                }
                // A line more than the title, so that when it happened is not cut off.
                Text("\(row.reason) · \(when)")
                    .font(dense ? .footnote : .subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(dense ? 1 : textSize.isAccessibilitySize ? 4 : 2)
            }
            Spacer(minLength: 0)
        }
        .frame(minHeight: dense ? 40 : 52)
        .contentShape(Rectangle())
    }

    /// How long ago it happened, or until when it is hidden.
    private var when: String {
        guard let until = row.notice.snoozedUntil else { return Times.shared.ago(at: row.notice.createdAt) }
        return "snoozed until \(Times.shared.moment(at: until.int64Value))"
    }

    /// The person it came from, badged with the reason; a reminder has no sender.
    @ViewBuilder
    private func sender(size: CGFloat) -> some View {
        if let actor = row.actor, row.notice.kind != .reminder {
            Avatar(person: actor, size: size)
                .overlay(alignment: .bottomTrailing) {
                    Image(systemName: symbol(of: row.notice.kind))
                        .font(.system(size: 9, weight: .semibold))
                        .foregroundStyle(.secondary)
                        .frame(width: 18, height: 18)
                        .background(Palette.popover, in: Circle())
                        .offset(x: 3, y: 3)
                }
        } else {
            Image(systemName: symbol(of: row.notice.kind))
                .foregroundStyle(.secondary)
                .frame(width: size, height: size)
                .background(Palette.controlActive, in: Circle())
        }
    }
}

/// What can be done with a notification that is about no issue, and when to be told again.
private struct NoticeSheet: View {
    let row: NoticeRow
    let model: InboxViewModel

    var body: some View {
        SheetFrame(title: row.notice.issue?.identifier ?? "Notification", onClose: { model.actOn(row: nil) }) {
            List {
                Section {
                    Button(
                        row.notice.read ? "Mark as unread" : "Mark as read",
                        systemImage: "envelope.open"
                    ) { model.setRead(row: row, read: !row.notice.read) }
                    if row.notice.snoozedUntil != nil {
                        Button("Unsnooze", systemImage: "bell") { model.unsnooze(row: row) }
                    }
                }
                Section(row.notice.snoozedUntil == nil ? "Snooze" : "Snooze again") {
                    ForEach(Times.shared.snoozes(), id: \.name) { choice in
                        ChoiceRow(
                            title: choice.name,
                            selected: false,
                            detail: Times.shared.moment(at: choice.at)
                        ) {
                            model.snooze(row: row, until: choice.at)
                        } leading: {
                            Image(systemName: "clock")
                        }
                    }
                }
                Section {
                    Button("Delete notification", systemImage: "trash", role: .destructive) {
                        model.archive(row: row)
                    }
                }
            }
        }
    }
}

/// Which kinds of notification to see: any number of them, none meaning all.
private struct KindsSheet: View {
    let view: Shared.InboxView
    let model: InboxViewModel

    var body: some View {
        SheetFrame(title: "Filter", onClose: { model.filter(open: false) }) {
            List {
                if !view.kinds.isEmpty {
                    Button("Clear filters") { choose([]) }
                }
                ForEach(NoticeKind.allCases, id: \.self) { kind in
                    ChoiceRow(title: kind.label(), selected: view.kinds.contains(kind)) {
                        choose(view.kinds.symmetricDifference([kind]))
                    } leading: {
                        Image(systemName: symbol(of: kind))
                    }
                }
            }
        }
    }

    private func choose(_ kinds: Set<NoticeKind>) {
        model.choose(view: Shared.InboxView(
            showRead: view.showRead,
            showSnoozed: view.showSnoozed,
            unreadFirst: view.unreadFirst,
            kinds: kinds
        ))
    }
}
