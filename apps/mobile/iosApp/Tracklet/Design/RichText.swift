@preconcurrency import Shared
import SwiftUI

private let indent: CGFloat = 20

/// Descriptions and comments, line by line, as the other Tracklet apps write them.
struct RichText: View {
    let lines: [Line]
    var font: Font = .body

    var body: some View {
        let blocks = TextBlocksKt.blocks(lines: lines)
        VStack(alignment: .leading, spacing: 8) {
            ForEach(blocks.indices, id: \.self) { index in
                block(blocks[index])
            }
        }
        .font(font)
        .frame(maxWidth: .infinity, alignment: .leading)
        .opensAttachedFiles()
    }

    @ViewBuilder
    private func block(_ block: any TextBlock) -> some View {
        switch onEnum(of: block) {
        case .single(let single): RichLine(line: single.line, number: Int(single.number))
        case .code(let code): Preformatted(text: code.text)
        case .diagram(let diagram): DiagramBlock(source: diagram.source)
        case .table(let table): TableBlock(rows: table.rows)
        case .toggle(let toggle): ToggleBlock(summary: toggle.summary, inside: toggle.inside)
        }
    }
}

/// The words of some spans with their looks. Only addresses that leave the app safely are opened.
func styled(_ spans: [Span]) -> AttributedString {
    var all = AttributedString()
    for span in spans {
        var piece = AttributedString(span.text)
        var intent: InlinePresentationIntent = []
        if span.bold { intent.insert(.stronglyEmphasized) }
        if span.italic { intent.insert(.emphasized) }
        if span.strike { intent.insert(.strikethrough) }
        if span.code {
            intent.insert(.code)
            piece.backgroundColor = Palette.controlActive
        }
        if !intent.isEmpty { piece.inlinePresentationIntent = intent }
        if span.mention != nil { piece.foregroundColor = Palette.accent }
        if let link = span.link,
           link.hasPrefix("https://") || link.hasPrefix("http://") || attachedFile(link: link) != nil,
           let url = URL(string: link) {
            piece.link = url
            piece.foregroundColor = Palette.textLink
        }
        all += piece
    }
    return all
}

private struct RichLine: View {
    let line: Line
    var number = 0

    var body: some View {
        content.padding(.leading, indent * CGFloat(line.indent))
    }

    @ViewBuilder
    private var content: some View {
        switch line.kind {
        case .heading1: words.font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader)
        case .heading2: words.font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
        case .heading3: words.fontWeight(.semibold).accessibilityAddTraits(.isHeader)
        case .bullet: marked { Text("•").foregroundStyle(.secondary) }
        case .numbered: marked { Text("\(number).").foregroundStyle(.secondary) }
        case .todo:
            marked {
                Image(systemName: "square").foregroundStyle(.secondary).accessibilityLabel(SharedWords.shared.controlNotDone)
            }
        case .done:
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Image(systemName: "checkmark.square.fill")
                    .foregroundStyle(Palette.accent)
                    .accessibilityLabel(SharedWords.shared.controlDone)
                words.strikethrough().foregroundStyle(.secondary)
            }
        case .quote:
            words
                .foregroundStyle(.secondary)
                .padding(.leading, 14)
                .overlay(alignment: .leading) {
                    RoundedRectangle(cornerRadius: 2).fill(Palette.borderStrong).frame(width: 3)
                }
        case .divider: Divider()
        case .image: Picture(line: line)
        case .detail: words.foregroundStyle(.secondary).padding(.leading, indent)
        default:
            if let file = loneFile(line: line) {
                FileCard(link: file, words: line.text)
            } else {
                words
            }
        }
    }

    private var words: some View {
        Text(styled(line.spans))
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func marked(@ViewBuilder _ marker: () -> some View) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            marker().frame(minWidth: indent)
            words
        }
    }
}

private struct ToggleBlock: View {
    let summary: Line
    let inside: [Line]
    @State private var open = false

    var body: some View {
        DisclosureGroup(isExpanded: $open) {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(inside.indices, id: \.self) { RichLine(line: inside[$0]) }
            }
            .padding(.top, 8)
        } label: {
            Text(styled(summary.spans)).foregroundStyle(.primary)
        }
        .padding(.leading, indent * CGFloat(summary.indent))
    }
}

private struct Preformatted: View {
    let text: String

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            Text(text)
                .font(.footnote.monospaced())
                .textSelection(.enabled)
                .padding(12)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.controlActive, in: RoundedRectangle(cornerRadius: 10))
    }
}

/// A grid as wide as its words ask, scrolled sideways when the screen is narrower.
private struct TableBlock: View {
    let rows: [[[Span]]]

    var body: some View {
        let columns = rows.map(\.count).max() ?? 0
        ScrollView(.horizontal, showsIndicators: false) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(rows.indices, id: \.self) { row in
                    GridRow {
                        ForEach(0..<columns, id: \.self) { column in
                            Text(styled(column < rows[row].count ? rows[row][column] : []))
                                .font(.subheadline.weight(row == 0 ? .semibold : .regular))
                                .frame(minWidth: 72, maxWidth: 220, maxHeight: .infinity, alignment: .topLeading)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .border(Palette.borderSubtle, width: 0.5)
                        }
                    }
                }
            }
        }
    }
}

/// A picture of an attached file or of the web; its words stand in until, or unless, it is had.
private struct Picture: View {
    let line: Line
    @State private var image: UIImage?
    @State private var address: URL?
    @Environment(\.openURL) private var openURL

    private var link: String? { line.spans.compactMap(\.link).first }

    var body: some View {
        Group {
            if let image {
                let share = CGFloat(TextBlocksKt.widthOf(link: link))
                Image(uiImage: image)
                    .resizable()
                    .scaledToFit()
                    .clipShape(RoundedRectangle(cornerRadius: 10))
                    .containerRelativeFrame(.horizontal, alignment: .leading) { width, _ in
                        (width - 40) * share
                    }
                    .onTapGesture { if let address { openURL(address) } }
                    // A picture without words of its own is still said to be one.
                    .accessibilityLabel(line.text.isEmpty ? SharedWords.shared.controlPicture : line.text)
                    .accessibilityAddTraits(address == nil ? .isImage : [.isImage, .isButton])
                    .accessibilityAction { if let address { openURL(address) } }
            } else {
                SwiftUI.Label(line.text.isEmpty ? SharedWords.shared.controlPicture : line.text, systemImage: "paperclip")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
        }
        .task(id: link) { await load() }
    }

    private func load() async {
        guard let link else { return }
        if let kept = Pictures.shared.object(forKey: link as NSString) {
            image = kept
        }
        guard let signed = try? await Services.shared.media.address(link: link), let url = URL(string: signed)
        else { return }
        address = url
        guard image == nil, let (data, _) = try? await Pictures.session.data(from: url),
              let loaded = UIImage(data: data)
        else { return }
        // The address changes each time it is signed; the file it names does not.
        Pictures.shared.setObject(loaded, forKey: link as NSString)
        image = loaded
    }
}

/// Pictures stay in memory only: attached files are private, and are not left on the phone.
enum Pictures {
    nonisolated(unsafe) static let shared = NSCache<NSString, UIImage>()
    static let session = URLSession(configuration: .ephemeral)
}
