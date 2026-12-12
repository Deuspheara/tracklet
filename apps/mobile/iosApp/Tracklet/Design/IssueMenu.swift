/// The desktop's menu of one or more issues (`issueMenu` in the shared code), as a list's rows
/// offer it on a right click or a long press: the same entries in the same order, with their keys.
/// An entry that opens a page of choices opens the property's sheet.

@preconcurrency import Shared
import SwiftUI

struct IssueMenu: View {
    let id: String
    let model: IssueListViewModel
    let open: () -> Void

    var body: some View {
        let items = model.state.value.rowMenu(id: id)
        ForEach(items.indices, id: \.self) { index in
            switch onEnum(of: items[index]) {
            case .header(let header):
                Text(header.text)
            case .entry(let entry):
                line(entry)
                if entry.separatorAfter { Divider() }
            }
        }
    }

    @ViewBuilder
    private func line(_ entry: MenuItemEntry) -> some View {
        if entry.action == .theCopy {
            Menu(SharedWords.shared.rowCopy, systemImage: "doc.on.doc") {
                ForEach(IssueListViewModelKt.listCopyEntries(), id: \.action) { button($0) }
            }
        } else {
            button(entry)
        }
    }

    private func button(_ entry: MenuItemEntry) -> some View {
        Button(
            entry.title,
            systemImage: Self.glyph(of: entry.action),
            role: entry.destructive ? .destructive : nil
        ) {
            Self.run(entry.action, on: id, model: model, open: open)
        }
        // Shown beside the entry, as the desktop's menu shows it.
        .keyboardShortcut(entry.keys?.chords.count == 1 ? entry.keys?.chords.first?.shortcut : nil)
    }

    /// Do `action` to `id` and what is picked with it. Opening and the clipboard are the screen's.
    static func run(_ action: IssueAction, on id: String, model: IssueListViewModel, open: () -> Void) {
        switch action {
        case .open:
            open()
        case .copyId, .copyUrl, .copyBranch, .copyTitle:
            // The list says what was copied.
            guard let text = model.clipboard(action: action, id: id) else { return }
            UIPasteboard.general.string = text
        default:
            model.perform(action: action, id: id)
        }
    }

    /// The menu entry a key of the registry stands for, in a list.
    static func action(for command: Shared.Command) -> IssueAction? {
        switch command {
        case .pickStatus: .status
        case .pickAssignee: .assign
        case .pickPriority: .priority
        case .pickLabel: .labels
        case .pickDue: .dueDate
        case .pickEstimate: .estimate
        case .duplicateIssue: .duplicate
        case .archive: .archive
        case .deleteIssue: .delete
        case .copyIssueId: .copyId
        case .copyLink: .copyUrl
        default: nil
        }
    }

    static func glyph(of action: IssueAction) -> String {
        switch action {
        case .status: symbol(of: IssueProperty.status)
        case .assign: symbol(of: IssueProperty.assignee)
        case .assignToMe: "person.crop.circle.badge.checkmark"
        case .priority: symbol(of: IssueProperty.priority)
        case .labels: symbol(of: IssueProperty.labels)
        case .dueDate: symbol(of: IssueProperty.due)
        case .estimate: symbol(of: IssueProperty.estimate)
        case .project: symbol(of: IssueProperty.project)
        case .cycle: symbol(of: IssueProperty.cycle)
        case .duplicate: "plus.square.on.square"
        case .open: "arrow.up.right.square"
        case .archive: "archivebox"
        case .delete: "trash"
        case .copyId: "number"
        case .copyUrl: "link"
        case .copyBranch: "arrow.triangle.branch"
        case .copyTitle: "textformat"
        default: "circle"
        }
    }
}

extension View {
    /// A row under the pointer takes the rows' hover fill, as in the TRK-228 prototype (v2, iPad).
    /// A finger sees nothing of it.
    func pointerRow() -> some View {
        modifier(PointerRow())
    }
}

private struct PointerRow: ViewModifier {
    @State private var hovered = false
    @Environment(\.wide) private var wide

    func body(content: Content) -> some View {
        content
            .background {
                RoundedRectangle(cornerRadius: 12)
                    .fill(hovered ? Palette.rowHover : Color.clear)
                    .padding(.horizontal, -12)
                    // The iPad shell's rows have no insets of their own.
                    .padding(.vertical, wide ? 0 : -4)
            }
            .onHover { hovered = $0 }
    }
}

extension View {
    /// On the iPad shell, a list row without the list's own top and bottom insets, so that the row
    /// is its content's height (the TRK-228 prototype's 44 pt). Before iOS 26 the list keeps them.
    @ViewBuilder
    func flushRow(_ flush: Bool) -> some View {
        if #available(iOS 26.0, *), flush {
            listRowInsets(.vertical, 0)
        } else {
            self
        }
    }
}
