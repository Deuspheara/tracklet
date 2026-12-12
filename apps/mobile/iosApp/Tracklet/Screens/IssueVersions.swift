/// What one version of an issue's description changed, line by line, as the server drew it.

@preconcurrency import Shared
import SwiftUI

struct VersionSheet: View {
    let look: VersionLook?
    let onRetry: (String) -> Void
    let onClose: () -> Void

    var body: some View {
        SheetFrame(title: look?.detail.map { SharedWords.shared.versionNumber(number: $0.version.number) } ?? SharedWords.shared.versionTitle, onClose: onClose) {
            List {
                if let detail = look?.detail {
                    Section {
                        ForEach(Array(detail.hunks.enumerated()), id: \.offset) { _, hunk in
                            Text(SharedWords.shared.versionLine(number: hunk.newStart)).font(.caption).foregroundStyle(.secondary)
                            ForEach(Array(hunk.lines.enumerated()), id: \.offset) { _, line in
                                Changed(line: line)
                            }
                        }
                        if detail.hunks.isEmpty { Text(SharedWords.shared.versionNothing).foregroundStyle(.secondary) }
                    } header: {
                        Text(
                            "\(detail.version.authorName), \(Times.shared.ago(at: detail.version.updatedAt)) · "
                                + "+\(detail.version.added) −\(detail.version.removed)"
                        )
                    }
                } else if look?.failed == true {
                    Text(SharedWords.shared.versionFailed).foregroundStyle(.secondary)
                    Button(SharedWords.shared.cyclesRetry) { if let id = look?.id { onRetry(id) } }
                } else {
                    ProgressView()
                }
            }
        }
    }
}

/// A kept, added or removed line, marked by its sign and its colour; read aloud with what happened to it.
private struct Changed: View {
    let line: DiffLine

    var body: some View {
        let (sign, tone, said): (String, Color, String) = switch line.change {
        case .added: ("+", Palette.ok, SharedWords.shared.versionAdded)
        case .removed: ("−", Palette.danger, SharedWords.shared.versionRemoved)
        default: (" ", .clear, SharedWords.shared.versionUnchanged)
        }
        Text("\(sign) \(line.text)")
            .font(.footnote.monospaced())
            .foregroundStyle(line.change == .kept ? .secondary : .primary)
            .listRowBackground(tone.opacity(0.14))
            .accessibilityLabel("\(said): \(line.text)")
    }
}
