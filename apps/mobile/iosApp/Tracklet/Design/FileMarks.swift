/// What a file looks like before it is opened: its small picture, or the icon of its kind.
import ImageIO
@preconcurrency import Shared
import SwiftUI

/// The side of a file's thumbnail or icon: rows with and without a picture line up.
let fileMarkSide: CGFloat = 36

extension EnvironmentValues {
    /// The files of the issue shown, so that a text can say the size and kind of those it names.
    @Entry var textFiles: [Attachment] = []
}

struct FileMark: View {
    let name: String
    let contentType: String
    /// The attached file, as `attachment:<id>`; nil for one not sent yet, read through `bytes`.
    var link: String?
    var bytes: (() async -> Data?)?
    @State private var picture: UIImage?
    @Environment(\.displayScale) private var scale

    var body: some View {
        Group {
            if let picture {
                Image(uiImage: picture).resizable().scaledToFill()
            } else {
                Image(systemName: symbol).font(.system(size: 16)).foregroundStyle(Palette.textSecondary)
            }
        }
        .frame(width: fileMarkSide, height: fileMarkSide)
        .background(Palette.controlActive)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        // The row says the file's name.
        .accessibilityHidden(true)
        .task(id: link) { await load() }
    }

    private var symbol: String {
        switch fileKind(filename: name, contentType: contentType) {
        case .image: "photo"
        case .video: "film"
        case .audio: "waveform"
        case .pdf: "doc.richtext"
        case .sheet: "tablecells"
        case .code: "chevron.left.forwardslash.chevron.right"
        case .archive: "doc.zipper"
        case .text: "doc.text"
        case .unknown: "doc"
        }
    }

    private func load() async {
        guard hasThumbnail(contentType: contentType) else { return }
        let key = link.map { "mark:\($0)" as NSString }
        if let key, let kept = Pictures.shared.object(forKey: key) {
            picture = kept
            return
        }
        var data = await bytes?()
        if data == nil, let link, let signed = try? await Services.shared.media.address(link: link),
           let url = URL(string: signed) {
            data = try? await Pictures.session.data(from: url).0
        }
        // Decoded at the size it is drawn: a photo at full size for each row would fill the memory.
        let options = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            // Three times the side, so that a wide picture still fills the square sharply.
            kCGImageSourceThumbnailMaxPixelSize: fileMarkSide * scale * 3,
        ] as CFDictionary
        guard let data, let source = CGImageSourceCreateWithData(data as CFData, nil),
              let small = CGImageSourceCreateThumbnailAtIndex(source, 0, options)
        else { return }
        let loaded = UIImage(cgImage: small)
        if let key { Pictures.shared.setObject(loaded, forKey: key) }
        picture = loaded
    }
}

/// A file named on a line of its own: its mark, its name and its size. A tap opens it.
struct FileCard: View {
    let link: String
    let words: String
    @Environment(\.textFiles) private var files
    @Environment(\.openURL) private var openURL

    var body: some View {
        let id = attachedFile(link: link)
        let file = files.first { $0.id == id }
        let name = file?.filename ?? words.trimmingCharacters(in: .whitespaces)
        Button {
            if let url = URL(string: link) { openURL(url) }
        } label: {
            HStack(spacing: 12) {
                FileMark(name: name, contentType: file?.contentType ?? "", link: link)
                Text(name).font(.subheadline).foregroundStyle(.primary).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 0)
                if let file {
                    Text(PageWordsKt.fileSize(bytes: file.size)).font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(8)
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(Palette.borderSubtle))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

extension View {
    /// Opens `attachment:` links through a signed address asked for at the tap.
    func opensAttachedFiles() -> some View { modifier(AttachedFileLinks()) }
}

private struct AttachedFileLinks: ViewModifier {
    @Environment(\.openURL) private var outside

    func body(content: Content) -> some View {
        content.environment(\.openURL, OpenURLAction { url in
            guard url.scheme == "attachment" else { return .systemAction }
            Task {
                guard let signed = try? await Services.shared.media.address(link: url.absoluteString),
                      let address = URL(string: signed)
                else { return }
                outside(address)
            }
            return .handled
        })
    }
}
