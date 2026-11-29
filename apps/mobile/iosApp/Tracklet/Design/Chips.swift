/// Chips of properties, and the layout that wraps them.

@preconcurrency import Shared
import SwiftUI

/// A property of an issue: what stands for it, and its value as words. `quiet` for one that is
/// not set. `name` is read aloud in place of the words. With no action it only says how things stand.
struct Chip<Leading: View>: View {
    let name: String
    var label: String?
    var quiet = false
    var action: (() -> Void)?
    @ViewBuilder var leading: Leading
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if let action {
            Button(action: action) { look }
                .buttonStyle(.plain)
                .accessibilityLabel(name)
        } else {
            look.accessibilityElement(children: .ignore).accessibilityLabel(name)
        }
    }

    private var look: some View {
        HStack(spacing: 7) {
            leading
            if let label {
                Text(label)
                    .font(.subheadline)
                    .foregroundStyle(quiet ? .secondary : .primary)
                    .lineLimit(textSize.isAccessibilitySize ? 3 : 1)
            }
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 36)
        .background(Palette.controlActive, in: Capsule())
        .contentShape(Capsule())
    }
}

/// Things laid side by side, going on to the next line when there is no more room.
struct Flow: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        let places = place(subviews, in: width)
        return CGSize(
            width: proposal.width ?? places.map { $0.maxX }.max() ?? 0,
            height: places.map { $0.maxY }.max() ?? 0
        )
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (subview, frame) in zip(subviews, place(subviews, in: bounds.width)) {
            subview.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY),
                proposal: ProposedViewSize(frame.size)
            )
        }
    }

    private func place(_ subviews: Subviews, in width: CGFloat) -> [CGRect] {
        var x: CGFloat = 0
        var y: CGFloat = 0
        var line: CGFloat = 0
        return subviews.map { subview in
            var size = subview.sizeThatFits(.unspecified)
            if size.width > width {
                // Too long for one line: as tall as it takes at the width there is.
                size = subview.sizeThatFits(ProposedViewSize(width: width, height: nil))
                size.width = min(size.width, width)
            }
            if x > 0, x + size.width > width {
                x = 0
                y += line + spacing
                line = 0
            }
            let frame = CGRect(origin: CGPoint(x: x, y: y), size: size)
            x += size.width + spacing
            line = max(line, size.height)
            return frame
        }
    }
}
