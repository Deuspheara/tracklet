/// The small pieces screens share: empty states, rows of choices and the glass of the system.

@preconcurrency import Shared
import SwiftUI

/// A screen with nothing to list says so quietly in its middle.
struct QuietScreen<Actions: View>: View {
    let title: String
    var symbol: String?
    var detail: String?
    @ViewBuilder var actions: Actions

    var body: some View {
        ContentUnavailableView {
            if let symbol {
                SwiftUI.Label(title, systemImage: symbol)
            } else {
                Text(title).font(.body).foregroundStyle(.secondary)
            }
        } description: {
            // The system sets this larger than the quiet title above it.
            if let detail { Text(detail).font(.subheadline) }
        } actions: {
            actions
        }
    }
}


extension QuietScreen where Actions == EmptyView {
    init(title: String, symbol: String? = nil, detail: String? = nil) {
        self.init(title: title, symbol: symbol, detail: detail) {}
    }
}

extension View {
    /// Reads `words` out when they appear or change: a failure drawn on the page is otherwise silent.
    func readOut(_ words: String) -> some View {
        onAppear { UIAccessibility.post(notification: .announcement, argument: words) }
            .onChange(of: words) { _, now in UIAccessibility.post(notification: .announcement, argument: now) }
    }
}

/// A failure under a list that still shows what it kept.
struct FailureRow: View {
    let failure: any Failure
    var retry: (() -> Void)?

    var body: some View {
        HStack {
            Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
            Spacer()
            if let retry { Button(SharedWords.shared.listRetry, action: retry).font(.subheadline) }
        }
    }
}

/// A button for what cannot be taken back: it asks once more, with the same words.
struct AskedButton<Content: View>: View {
    let words: String
    let action: () -> Void
    @ViewBuilder var label: Content
    @State private var asking = false

    var body: some View {
        Button(role: .destructive) { asking = true } label: { label }
            .confirmationDialog(words, isPresented: $asking) {
                Button(words, role: .destructive, action: action)
            }
    }
}

extension View {
    /// A control drawn smaller than 44 points takes touches around it too: `extra` on each side.
    func widerTouch(_ extra: CGFloat) -> some View {
        contentShape([.interaction, .accessibility], Rectangle().inset(by: -extra))
    }

    /// A field that grows with its words keeps its height when the text size is lowered: this
    /// makes it anew at each size, so that it is measured again.
    func remeasuredWithTextSize() -> some View { modifier(Remeasured()) }
}

private struct Remeasured: ViewModifier {
    @Environment(\.dynamicTypeSize) private var textSize

    func body(content: Content) -> some View { content.id(textSize) }
}

/// Says that something is still to be sent.
struct WaitingMark: View {
    var body: some View {
        Text(SharedWords.shared.listNotSent).font(.caption).foregroundStyle(.secondary)
    }
}

/// A row of a form or of choices, with what stands for it and a check when chosen.
struct ChoiceRow<Leading: View>: View {
    let title: String
    let selected: Bool
    var detail: String?
    let action: () -> Void
    @ViewBuilder var leading: Leading
    /// Symbols grow with the text.
    @ScaledMetric(relativeTo: .body) private var leadingWidth: CGFloat = 24

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                leading.frame(width: leadingWidth).accessibilityHidden(true)
                Paired {
                    Text(title)
                } second: {
                    if let detail { Text(detail).font(.subheadline).foregroundStyle(.secondary) }
                }
                if selected {
                    Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(Palette.accent)
                }
            }
            .contentShape(Rectangle())
        }
        .tint(.primary)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The two ends of a row, or one under the other at the accessibility text sizes, where side by
/// side they would break words.
struct Paired<First: View, Second: View>: View {
    @Environment(\.dynamicTypeSize) private var textSize
    @ViewBuilder var first: First
    @ViewBuilder var second: Second

    var body: some View {
        if textSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 2) {
                first
                second
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            HStack {
                first
                Spacer()
                second
            }
        }
    }
}

extension ChoiceRow where Leading == EmptyView {
    init(title: String, selected: Bool, detail: String? = nil, action: @escaping () -> Void) {
        self.init(title: title, selected: selected, detail: detail, action: action) { EmptyView() }
    }
}

/// The compose button every screen has at its top right.
struct ComposeButton: View {
    // A bar button's label can be read (VoiceOver, UI tests) before the environment
    // reaches it: a required router would end the app there.
    @Environment(Router.self) private var router: Router?

    var body: some View {
        Button(SharedWords.shared.navNewIssue, systemImage: "square.and.pencil") { router?.compose() }
    }
}

extension View {
    /// A list in the theme's colours: rows on the canvas, no inset cards.
    func canvasList() -> some View {
        listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(Palette.canvas)
    }

    /// The glass of the system on iOS 26 and later, its material before. A [tint] fills it where what
    /// is written on it must not be mixed up with what scrolls behind.
    @ViewBuilder
    func glassPanel(cornerRadius: CGFloat = 24, tint: Color? = nil) -> some View {
        if #available(iOS 26.0, *) {
            glassEffect(.regular.tint(tint).interactive(), in: .rect(cornerRadius: cornerRadius))
        } else {
            background(tint ?? .clear, in: RoundedRectangle(cornerRadius: cornerRadius))
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: cornerRadius))
        }
    }
}
