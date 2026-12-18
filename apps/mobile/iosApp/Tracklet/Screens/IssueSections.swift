/// The cards of an issue's page: sub-issues, relations, files and links.

@preconcurrency import Shared
import SwiftUI

/// A quiet card of related things under a heading.
private struct Card<Rows: View>: View {
    let title: String
    var count: String?
    @ViewBuilder var rows: Rows

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(title).accessibilityAddTraits(.isHeader)
                Spacer()
                if let count { Text(count) }
            }
            .font(.subheadline)
            .foregroundStyle(.secondary)
            .padding(.vertical, 4)
            rows
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Palette.controlActive.opacity(0.5), in: RoundedRectangle(cornerRadius: 16))
    }
}

private struct Entry<Mark: View>: View {
    let words: String
    var detail: String?
    var chip: String?
    let action: () -> Void
    @ViewBuilder var mark: Mark

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                mark.frame(minWidth: 20)
                Text(words).font(.subheadline).foregroundStyle(.primary).lineLimit(1)
                Spacer(minLength: 0)
                if let detail { Text(detail).font(.caption).foregroundStyle(.secondary) }
                if let chip { Chip(name: chip, label: chip) { EmptyView() } }
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct StateMark: View {
    let directory: Directory
    let stateId: String

    var body: some View {
        let state = directory.state(id: stateId)
        StatusGlyph(kind: state?.kind ?? .backlog, name: state?.name ?? "")
    }
}

struct SubIssues: View {
    let page: IssueDetail
    let directory: Directory
    let model: IssuePageViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane

    var body: some View {
        let done = page.children.filter { directory.state(id: $0.stateId)?.kind == .done }.count
        Card(title: SharedWords.shared.pageSubIssues, count: "\(done)/\(page.children.count)") {
            ForEach(page.children) { child in
                // One filed here and not yet sent has no number.
                Entry(words: child.identifier.isEmpty
                    ? SharedWords.shared.pageChildNotSent(title: child.title)
                    : "\(child.identifier): \(child.title)") {
                    router.open(.issue(child.id), from: pane)
                } mark: {
                    StateMark(directory: directory, stateId: child.stateId)
                }
            }
            Entry(words: SharedWords.shared.rowAddSubIssue) {
                model.open(overlay: OverlaySubIssue(title: ""))
            } mark: {
                Image(systemName: "plus").foregroundStyle(.secondary)
            }
        }
    }
}

struct Relations: View {
    let page: IssueDetail
    let directory: Directory
    let model: IssuePageViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane

    var body: some View {
        Card(title: SharedWords.shared.pageRelations) {
            ForEach(page.relations.sorted { order($0.kind) < order($1.kind) }) { relation in
                Entry(
                    words: "\(relation.issue.identifier): \(relation.issue.title)",
                    detail: relation.kind.title()
                ) {
                    router.open(.issue(relation.issue.id), from: pane)
                } mark: {
                    StateMark(directory: directory, stateId: relation.issue.stateId)
                }
                .contextMenu {
                    Button(SharedWords.shared.rowOpen, systemImage: "arrow.up.right.square") {
                        router.open(.issue(relation.issue.id), from: pane)
                    }
                    Button(SharedWords.shared.pageRemoveRelation, systemImage: "trash", role: .destructive) {
                        model.unrelate(relationId: relation.id)
                    }
                }
            }
        }
    }

    private func order(_ kind: RelationKind) -> Int {
        RelationKind.allCases.firstIndex(of: kind) ?? 0
    }
}

/// Attached files and the code that names the issue.
struct Files: View {
    let page: IssueDetail
    let model: IssuePageViewModel
    @Environment(\.openURL) private var openURL

    var body: some View {
        Card(title: SharedWords.shared.pageFiles) {
            ForEach(page.attachments) { file in
                Entry(words: file.filename, detail: PageWordsKt.fileSize(bytes: file.size)) {
                    model.openFile(attachmentId: file.id)
                } mark: {
                    FileMark(name: file.filename, contentType: file.contentType, link: "attachment:\(file.id)")
                }
            }
            ForEach(page.codeLinks) { link in
                Entry(words: link.title.isEmpty ? link.reference : link.title) {
                    // Only an address that leaves the app safely is opened.
                    if link.url.hasPrefix("https://"), let url = URL(string: link.url) { openURL(url) }
                } mark: {
                    Image(systemName: "arrow.triangle.pull")
                        .foregroundStyle(.secondary)
                        // As wide as a file's mark when there are files above, so the words line up.
                        .frame(width: page.attachments.isEmpty ? nil : fileMarkSide)
                }
            }
        }
    }
}

/// The branches people work on the issue in, each with how far it has got.
struct Branches: View {
    let page: IssueDetail
    let directory: Directory
    @Environment(\.openURL) private var openURL

    var body: some View {
        Card(title: SharedWords.shared.pageBranches) {
            ForEach(page.branches) { branch in
                Entry(
                    words: branch.branch,
                    detail: directory.person(id: branch.userId)?.name,
                    chip: branch.chipLabel
                ) {
                    // Only an address that leaves the app safely is opened.
                    if let link = branch.linkUrl, link.hasPrefix("https://"), let url = URL(string: link) {
                        openURL(url)
                    }
                } mark: {
                    Image(systemName: "arrow.triangle.branch").foregroundStyle(.secondary)
                }
            }
        }
    }
}
