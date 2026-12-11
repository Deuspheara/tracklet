@preconcurrency import Shared
import SwiftUI
import UIKit

/// Compact cards under a text for its links to Figma, Loom, YouTube, Vimeo or Miro, as the web app
/// draws them. What a link previews as and its thumbnail come from the server: the app never asks
/// the link itself. A link without a preview stays a plain link and takes no room here.
struct LinkPreviews: View {
    let lines: [Line]
    @State private var previews: [Found] = []

    /// A link and what the server said of it.
    private struct Found: Identifiable {
        let link: String
        let preview: LinkPreview
        var id: String { link }
    }

    var body: some View {
        let links = LinkPreviewsKt.previewLinks(lines: lines)
        // Without a card this is nothing at all, so that a stack without spacing keeps its height.
        VStack(alignment: .leading, spacing: 6) {
            ForEach(previews) { LinkPreviewCard(link: $0.link, preview: $0.preview) }
        }
        .padding(.top, previews.isEmpty ? 0 : 8)
        .task(id: links) {
            var found: [Found] = []
            for link in links {
                if let preview = try? await Services.shared.media.preview(link: link) {
                    found.append(Found(link: link, preview: preview))
                }
            }
            previews = found
        }
    }
}

/// One link's card: its thumbnail or its kind's icon, its title, and who it is from.
struct LinkPreviewCard: View {
    let link: String
    let preview: LinkPreview
    @State private var thumbnail: UIImage?
    @Environment(\.openURL) private var openURL

    var body: some View {
        Button {
            if let url = URL(string: link) { openURL(url) }
        } label: {
            HStack(spacing: 12) {
                Group {
                    if let thumbnail {
                        Image(uiImage: thumbnail).resizable().scaledToFill().frame(width: 96, height: 56).clipped()
                    } else {
                        Image(systemName: symbol)
                            .font(.system(size: 14))
                            .foregroundStyle(Palette.textTertiary)
                            .frame(width: 56, height: 56)
                    }
                }
                .overlay(alignment: .trailing) { Rectangle().fill(Palette.borderSubtle).frame(width: 1) }
                VStack(alignment: .leading, spacing: 2) {
                    Text(preview.title ?? link)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(Palette.text)
                        .lineLimit(1)
                    HStack(spacing: 4) {
                        Image(systemName: symbol).font(.system(size: 9))
                        Text(byline).lineLimit(1)
                    }
                    .font(.caption)
                    .foregroundStyle(Palette.textTertiary)
                }
                Spacer(minLength: 0)
            }
            .padding(.trailing, 12)
            .frame(maxWidth: 480, minHeight: 56, alignment: .leading)
            .background(Palette.raised)
            .clipShape(RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).stroke(Palette.borderSubtle, lineWidth: 1))
            .contentShape(RoundedRectangle(cornerRadius: 8))
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityHint(SharedWords.shared.controlOpenLink)
        .task(id: preview.id) { await load() }
    }

    private var byline: String {
        [preview.providerName, preview.author].compactMap { $0 }.joined(separator: " · ")
    }

    /// The kind's icon, as the web app's: a pen for a design, play for a video, a board's panels.
    private var symbol: String {
        switch preview.kind {
        case .design: "pencil.tip"
        case .video: "play.fill"
        case .board: "rectangle.3.group"
        default: "link"
        }
    }

    private func load() async {
        guard preview.hasThumbnail,
              let bytes = try? await Services.shared.media.thumbnail(previewId: preview.id)
        else { return }
        thumbnail = UIImage(data: BridgeKt.dataOf(bytes: bytes))
    }
}
