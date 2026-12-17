import UIKit
import UniformTypeIdentifiers

/// The group the app and this extension both belong to.
private let group = "group.app.tavren.tracklet"

/// The most files one share brings.
private let filesMax = 10

/// What is left for the app, as `content.json` says it.
private struct Left: Codable {
    var title = ""
    var text = ""
    var files: [String] = []
}

/// Takes what another app shares and leaves it for Tracklet, which starts a new issue from it the
/// next time it comes forward. An extension cannot open its app, so it says so. Nothing of the
/// shared code runs here: an extension has little memory to run it in.
final class ShareViewController: UIViewController {
    private let words = UILabel()
    private let done = UIButton(configuration: .filled())
    /// A file was over the limit or could not be copied.
    private var leftOut = false

    override func viewDidLoad() {
        super.viewDidLoad()
        lay()
        Task { await keep() }
    }

    private func lay() {
        view.backgroundColor = .systemBackground
        words.text = String(localized: "phone.share.saving")
        words.numberOfLines = 0
        words.textAlignment = .center
        words.font = .preferredFont(forTextStyle: .body)
        words.adjustsFontForContentSizeCategory = true
        done.configuration?.title = String(localized: "phone.share.done")
        done.isEnabled = false
        done.addAction(
            UIAction { [weak self] _ in self?.extensionContext?.completeRequest(returningItems: nil) },
            for: .touchUpInside
        )
        let stack = UIStackView(arrangedSubviews: [words, done])
        stack.axis = .vertical
        stack.spacing = 24
        stack.alignment = .center
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            stack.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
        ])
    }

    private func keep() async {
        let kept = await write()
        words.text = kept
            ? String(localized: leftOut ? "phone.share.partly" : "phone.share.saved")
            : String(localized: "phone.share.refused")
        done.isEnabled = true
        UIAccessibility.post(notification: .announcement, argument: words.text)
    }

    /// Writes the share into a folder of its own, under a name the app skips until all is there.
    private func write() async -> Bool {
        let manager = FileManager.default
        guard let container = manager.containerURL(forSecurityApplicationGroupIdentifier: group) else {
            return false
        }
        let root = container.appendingPathComponent("Shared", isDirectory: true)
        let name = "\(Int(Date().timeIntervalSince1970 * 1000))-\(UUID().uuidString)"
        let writing = root.appendingPathComponent(".\(name)", isDirectory: true)
        do {
            // What is shared can be read only while the phone is unlocked, as the app's copy is.
            let sealed: [FileAttributeKey: Any] = [.protectionKey: FileProtectionType.complete]
            try manager.createDirectory(at: root, withIntermediateDirectories: true)
            try manager.setAttributes(sealed, ofItemAtPath: root.path)
            try manager.createDirectory(at: writing, withIntermediateDirectories: true, attributes: sealed)
            var left = Left()
            let items = extensionContext?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
            var texts: [String] = []
            for item in items {
                if left.title.isEmpty { left.title = item.attributedTitle?.string ?? "" }
                if let said = item.attributedContentText?.string, !said.isEmpty { texts.append(said) }
                for provider in item.attachments ?? [] {
                    if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier),
                       !provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
                        if let url = await url(of: provider) { texts.append(url.absoluteString) }
                    } else if let type = fileType(of: provider) {
                        if left.files.count < filesMax,
                           let file = await copy(provider, of: type, into: writing) {
                            left.files.append(file)
                        } else {
                            leftOut = true
                        }
                    } else if let text = await text(of: provider) {
                        texts.append(text)
                    }
                }
            }
            // Safari gives a page's title as the words and its address besides.
            var seen = Set<String>()
            left.text = texts.filter { $0 != left.title && seen.insert($0).inserted }.joined(separator: "\n")
            guard !left.title.isEmpty || !left.text.isEmpty || !left.files.isEmpty else {
                try? manager.removeItem(at: writing)
                return false
            }
            try JSONEncoder().encode(left)
                .write(to: writing.appendingPathComponent("content.json"), options: .completeFileProtection)
            try manager.moveItem(at: writing, to: root.appendingPathComponent(name, isDirectory: true))
            return true
        } catch {
            try? manager.removeItem(at: writing)
            return false
        }
    }

    private func fileType(of provider: NSItemProvider) -> UTType? {
        [UTType.image, UTType.pdf, UTType.movie].first {
            provider.hasItemConformingToTypeIdentifier($0.identifier)
        }
    }

    private func url(of provider: NSItemProvider) async -> URL? {
        await withCheckedContinuation { answer in
            _ = provider.loadObject(ofClass: URL.self) { url, _ in answer.resume(returning: url) }
        }
    }

    private func text(of provider: NSItemProvider) async -> String? {
        guard provider.canLoadObject(ofClass: String.self) else { return nil }
        return await withCheckedContinuation { answer in
            _ = provider.loadObject(ofClass: String.self) { text, _ in answer.resume(returning: text) }
        }
    }

    /// Copies the file the provider holds into `folder`, and says under which name.
    private func copy(_ provider: NSItemProvider, of type: UTType, into folder: URL) async -> String? {
        await withCheckedContinuation { answer in
            _ = provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { file, _ in
                // The file is gone once this returns: it is copied here and now.
                guard let file else {
                    answer.resume(returning: nil)
                    return
                }
                var name = file.lastPathComponent
                if FileManager.default.fileExists(atPath: folder.appendingPathComponent(name).path) {
                    name = "\(UUID().uuidString.prefix(8))-\(name)"
                }
                do {
                    let copied = folder.appendingPathComponent(name)
                    try FileManager.default.copyItem(at: file, to: copied)
                    // A copy keeps the protection of what it was copied from.
                    try FileManager.default.setAttributes(
                        [.protectionKey: FileProtectionType.complete], ofItemAtPath: copied.path
                    )
                    answer.resume(returning: name)
                } catch {
                    answer.resume(returning: nil)
                }
            }
        }
    }
}
