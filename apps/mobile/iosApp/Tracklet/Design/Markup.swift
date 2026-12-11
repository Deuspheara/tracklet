/// Writing rich text: the caret, naming people and the format bar.

@preconcurrency import Shared
import SwiftUI

/// Where the caret of a field stands, counted as the shared code counts, in UTF-16 units.
func caret(of selection: TextSelection?, in text: String) -> Int {
    guard let selection, case .selection(let range) = selection.indices,
          range.lowerBound <= text.endIndex
    else { return text.utf16.count }
    return range.lowerBound.utf16Offset(in: text)
}

/// A caret at `offset` UTF-16 units into `text`.
func selection(at offset: Int, in text: String) -> TextSelection {
    let index = String.Index(utf16Offset: min(offset, text.utf16.count), in: text)
    return TextSelection(insertionPoint: index)
}

/// The people whose name holds what is being typed after an `@`.
struct MentionChoices: View {
    @Binding var text: String
    @Binding var chosen: TextSelection?
    let people: [Person]
    let onMention: (Person) -> Void

    var body: some View {
        let found = matches
        if !found.isEmpty {
            VStack(spacing: 0) {
                ForEach(found) { person in
                    Button {
                        choose(person)
                    } label: {
                        HStack(spacing: 10) {
                            Avatar(person: person, size: 22).accessibilityHidden(true)
                            Text(person.name).foregroundStyle(.primary)
                            Spacer()
                        }
                        .padding(.horizontal, 16)
                        .frame(minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
            .glassPanel(cornerRadius: 18)
        }
    }

    private var typing: Typing {
        Typing(text: text, caret: Int32(caret(of: chosen, in: text)))
    }

    private var matches: [Person] {
        guard let typed = MarkupEditingKt.namedAt(typing: typing) else { return [] }
        return Array(
            people.filter { typed.isEmpty || $0.name.localizedCaseInsensitiveContains(typed) }.prefix(4)
        )
    }

    private func choose(_ person: Person) {
        let written = MarkupEditingKt.named(typing: typing, written: "@\(person.name)")
        text = written.text
        chosen = selection(at: Int(written.caret), in: written.text)
        onMention(person)
    }
}

/// The bar that makes the line under the caret a heading, a list item and so on.
struct FormatBar: View {
    @Binding var text: String
    @Binding var chosen: TextSelection?

    var body: some View {
        ForEach(MarkupEditingKt.formatKinds, id: \.self) { kind in
            Button(kind.said(), systemImage: symbol(of: kind)) {
                let typing = Typing(text: text, caret: Int32(caret(of: chosen, in: text)))
                let changed = MarkupEditingKt.toggled(typing: typing, kind: kind)
                text = changed.text
                chosen = selection(at: Int(changed.caret), in: changed.text)
            }
            .widerTouch(12)
        }
    }

    private func symbol(of kind: LineKind) -> String {
        switch kind {
        case .heading2: "textformat.size"
        case .bullet: "list.bullet"
        case .numbered: "list.number"
        case .todo: "checklist"
        case .quote: "text.quote"
        default: "chevron.left.forwardslash.chevron.right"
        }
    }
}
