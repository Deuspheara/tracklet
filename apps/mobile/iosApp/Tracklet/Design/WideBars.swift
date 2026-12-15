/// The iPad's bars, as in the TRK-228 prototype (style v2): Liquid Glass for what floats over the
/// content (the place's title in a capsule, its icon buttons sharing one capsule, a round tinted
/// "+", the tabs in a glass capsule and round 40 pt glass buttons beside them), the rows and the
/// pages under them as dense as the desktop's. Before iOS 26 the glass is the system's material.
/// A phone's screens never use these: they keep their own bars.

@preconcurrency import Shared
import SwiftUI

extension View {
    /// The glass of a floating control, in a capsule.
    @ViewBuilder
    func glassCapsule(interactive: Bool = false) -> some View {
        if #available(iOS 26.0, *) {
            glassEffect(interactive ? .regular.interactive() : .regular, in: .capsule)
        } else {
            background(.regularMaterial, in: Capsule())
        }
    }

    /// The glass of a floating panel: the sidebar, the palette, a toast.
    @ViewBuilder
    func glassRect(cornerRadius: CGFloat) -> some View {
        if #available(iOS 26.0, *) {
            glassEffect(.regular, in: .rect(cornerRadius: cornerRadius))
        } else {
            background(.regularMaterial, in: RoundedRectangle(cornerRadius: cornerRadius))
        }
    }

    /// On the iPad, the place's title in a glass capsule at the start of the bar, with its symbol,
    /// in place of the system's large title. The title stays the screen's for VoiceOver.
    @ViewBuilder
    func wideTitle(_ title: String, symbol: String, wide: Bool, mark: AnyView? = nil) -> some View {
        if wide {
            navigationBarTitleDisplayMode(.inline)
                .toolbar(removing: .title)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) { WideTitle(title: title, symbol: symbol, mark: mark) }
                }
        } else {
            self
        }
    }

    /// The bar under the iPad's top bar: tabs and their buttons, over which the list scrolls.
    @ViewBuilder
    func viewBar(_ shown: Bool, @ViewBuilder _ content: () -> some View) -> some View {
        if !shown {
            self
        } else if #available(iOS 26.0, *) {
            safeAreaBar(edge: .top) { WideViewBar(content: content()) }
        } else {
            safeAreaInset(edge: .top) { WideViewBar(content: content()) }
        }
    }
}

/// A place's title in the top bar: its symbol and its name. Drawn at its own size: a bar's item
/// is offered no width of its own, and a `Label` there shows its icon only.
struct WideTitle: View {
    let title: String
    let symbol: String
    /// Drawn in place of the symbol, for a place that has a mark of its own.
    var mark: AnyView?

    var body: some View {
        HStack(spacing: 8) {
            if let mark { mark } else { Image(systemName: symbol).foregroundStyle(.secondary) }
            Text(title).foregroundStyle(.primary)
        }
        .font(.subheadline.weight(.semibold))
        .lineLimit(1)
        .padding(.horizontal, 6)
        .fixedSize()
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// `words` cut to `most` characters, for a bar that cannot cut them itself.
func shortened(_ words: String, to most: Int) -> String {
    words.count > most ? String(words.prefix(most - 1)).trimmingCharacters(in: .whitespaces) + "…" : words
}

/// The round tinted "+" at the end of a list's bar: the one main action, as the HIG has it.
struct WideComposeButton: View {
    // A bar button's label can be read (VoiceOver, UI tests) before the environment
    // reaches it: a required router would end the app there.
    @Environment(Router.self) private var router: Router?

    var body: some View {
        if #available(iOS 26.0, *) {
            Button(SharedWords.shared.navNewIssue, systemImage: "plus") { router?.compose() }
                .labelStyle(.iconOnly)
                .buttonStyle(.glassProminent)
                .buttonBorderShape(.circle)
                .tint(Palette.accent)
        } else {
            Button(SharedWords.shared.navNewIssue, systemImage: "plus") { router?.compose() }
        }
    }
}

/// A list's tabs and buttons under its top bar. In a pane narrower than they are (the 340-point
/// list beside a detail), they scroll sideways: drawn at their own width, they would widen the
/// whole list past its pane, under the sidebar and the divider.
private struct WideViewBar<Content: View>: View {
    let content: Content

    var body: some View {
        ViewThatFits(in: .horizontal) {
            bar
            ScrollView(.horizontal, showsIndicators: false) { bar }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // At these sizes the tabs and the two buttons fit the 400-point list (`LayoutTokens.listWidth`).
    private var bar: some View {
        HStack(spacing: 6) { content }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
    }
}

/// One of a few close lists, in a glass capsule: the chosen one in a lighter capsule inside it.
struct GlassSegments<Choice: Hashable>: View {
    let choices: [Choice]
    let chosen: Choice
    let name: (Choice) -> String
    let choose: (Choice) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(choices, id: \.self) { choice in
                let on = choice == chosen
                Button { choose(choice) } label: {
                    Text(name(choice))
                        .font(.subheadline.weight(on ? .semibold : .medium))
                        .foregroundStyle(on ? Color.primary : Color.secondary)
                        .lineLimit(1)
                        .fixedSize()
                        .padding(.horizontal, 10)
                        .frame(minHeight: 32)
                        .background {
                            if on {
                                Capsule()
                                    .fill(Palette.sidebarActive)
                                    .shadow(color: .black.opacity(0.18), radius: 4, y: 2)
                            }
                        }
                        .widerTouch(6)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(4)
        .glassCapsule()
    }
}

/// A round 40 pt glass button beside the tabs.
struct GlassRoundButton: View {
    let title: String
    let symbol: String
    var on = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(on ? Palette.accent : Color.primary)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .glassCapsule(interactive: true)
        .accessibilityLabel(title)
    }
}

/// A round 40 pt glass menu beside the tabs.
struct GlassRoundMenu<Items: View>: View {
    let title: String
    let symbol: String
    @ViewBuilder let items: Items

    var body: some View {
        Menu {
            items
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(Color.primary)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .glassCapsule(interactive: true)
        .accessibilityLabel(title)
    }
}
