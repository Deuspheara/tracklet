@preconcurrency import Shared
import SwiftUI

/// Why, and what to add; once sent, whether to block the author too.
struct ReportSheet: View {
    let report: OverlayReport
    let directory: Directory
    let model: IssuePageViewModel
    @State private var note = ""

    static func title(of report: OverlayReport) -> String {
        if report.sent { return String(localized: "phone.report.sent") }
        return report.commentId == nil
            ? String(localized: "phone.report.issue")
            : String(localized: "phone.report.comment")
    }

    var body: some View {
        List {
            if report.sent {
                sent
            } else {
                asking
            }
        }
        .onAppear { note = report.note }
    }

    @ViewBuilder
    private var sent: some View {
        Text(String(localized: "phone.report.thanks")).foregroundStyle(.secondary)
        if let author = directory.blockable(authorId: report.authorId) {
            Button(String(format: String(localized: "phone.block.person"), author.name), role: .destructive) {
                model.askBlock(userId: author.id)
            }
        }
        Button(String(localized: "phone.report.done")) { model.close() }
    }

    @ViewBuilder
    private var asking: some View {
        Section(String(localized: "phone.report.reason")) {
            ForEach(ReportReason.allCases, id: \.self) { reason in
                ChoiceRow(title: words(for: reason), selected: reason == report.reason) {
                    model.writeReport(reason: reason, note: note)
                } leading: {
                    EmptyView()
                }
            }
        }
        Section {
            TextField(String(localized: "phone.report.note"), text: $note, axis: .vertical)
                .lineLimit(3...6)
                .onChange(of: note) { _, typed in
                    if typed != report.note { model.writeReport(reason: report.reason, note: typed) }
                }
                // The model holds no more than the server takes.
                .onChange(of: report.note) { _, kept in
                    if kept != note { note = kept }
                }
        }
        Section {
            if let failure = report.failure {
                Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
            }
            Button(String(localized: "phone.report.send")) { model.sendReport() }
                .disabled(report.reason == nil || report.busy)
        }
    }

    private func words(for reason: ReportReason) -> String {
        switch reason {
        case .abuse: String(localized: "phone.report.abuse")
        case .spam: String(localized: "phone.report.spam")
        case .illegal: String(localized: "phone.report.illegal")
        case .other: String(localized: "phone.report.other")
        }
    }
}

struct BlockSheet: View {
    let asked: OverlayBlock
    let model: IssuePageViewModel

    var body: some View {
        List {
            Text(String(localized: "phone.block.detail")).foregroundStyle(.secondary)
            if let failure = asked.failure {
                Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
            }
            Button(String(localized: "phone.block.confirm"), role: .destructive) { model.block() }
                .disabled(asked.busy)
            Button(String(localized: "phone.block.cancel")) { model.close() }
        }
    }
}
