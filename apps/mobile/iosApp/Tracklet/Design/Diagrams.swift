@preconcurrency import Shared
import SwiftUI

/// A diagram written as text: its drawing, or the text while that is asked for and for what
/// cannot be drawn.
struct DiagramBlock: View {
    let source: String
    @State private var drawn: Diagram?

    var body: some View {
        Group {
            if let drawn {
                DiagramDrawing(diagram: drawn)
            } else {
                ScrollView(.horizontal, showsIndicators: false) {
                    Text(source).font(.footnote.monospaced()).padding(12)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Palette.controlActive, in: RoundedRectangle(cornerRadius: 10))
            }
        }
        .task(id: source) { drawn = try? await Services.shared.media.diagram(source: source) }
    }
}

/// Room around the drawing for the strokes at its edge, in its own units.
private let edge: CGFloat = 2
private let arrow: CGFloat = 7
private let spread: CGFloat = 0.45

/// A flowchart as the server placed it, one of its units to a point, shrunk to fit if it must.
private struct DiagramDrawing: View {
    let diagram: Diagram

    var body: some View {
        let wide = CGFloat(diagram.width) + edge * 2
        let high = CGFloat(diagram.height) + edge * 2
        Canvas { context, size in
            let shrink = min(1, size.width / wide)
            context.scaleBy(x: shrink, y: shrink)
            for line in diagram.lines { path(line, context) }
            for box in diagram.boxes { draw(box, context) }
        }
        .aspectRatio(wide / high, contentMode: .fit)
        .frame(maxWidth: wide, alignment: .leading)
        .accessibilityLabel(SharedWords.shared.controlDiagram(name: diagram.boxes.map(\.label).joined(separator: ", ")))
    }

    private func path(_ line: DiagramLine, _ context: GraphicsContext) {
        let points = line.points.map { CGPoint(x: CGFloat($0.x) + edge, y: CGFloat($0.y) + edge) }
        guard points.count >= 2 else { return }
        var stroke = Path()
        stroke.addLines(points)
        context.stroke(stroke, with: .color(Palette.textTertiary), lineWidth: 1)
        if line.arrow {
            let tip = points[points.count - 1]
            let before = points[points.count - 2]
            let angle = atan2(tip.y - before.y, tip.x - before.x)
            var head = Path()
            head.move(to: tip)
            for side in [-spread, spread] {
                head.addLine(to: CGPoint(x: tip.x - arrow * cos(angle + side), y: tip.y - arrow * sin(angle + side)))
            }
            head.closeSubpath()
            context.fill(head, with: .color(Palette.textTertiary))
        }
        if !line.label.isEmpty {
            let middle = points.count / 2
            let at = CGPoint(
                x: (points[middle - 1].x + points[middle].x) / 2,
                y: (points[middle - 1].y + points[middle].y) / 2
            )
            // On a patch of the page's own colour, so that the stroke does not cross the letters.
            words(line.label, at: at, color: Palette.textSecondary, ground: Palette.canvas, context)
        }
    }

    private func draw(_ box: DiagramBox, _ context: GraphicsContext) {
        let frame = CGRect(
            x: CGFloat(box.x) + edge,
            y: CGFloat(box.y) + edge,
            width: CGFloat(box.w),
            height: CGFloat(box.h)
        )
        let outline: Path
        if box.shape == .choice {
            var diamond = Path()
            diamond.addLines([
                CGPoint(x: frame.midX, y: frame.minY),
                CGPoint(x: frame.maxX, y: frame.midY),
                CGPoint(x: frame.midX, y: frame.maxY),
                CGPoint(x: frame.minX, y: frame.midY),
            ])
            diamond.closeSubpath()
            outline = diamond
        } else {
            outline = Path(roundedRect: frame, cornerRadius: box.shape == .round ? frame.height / 2 : 6)
        }
        context.fill(outline, with: .color(Palette.popover))
        context.stroke(outline, with: .color(Palette.borderStrong), lineWidth: 1)
        words(box.label, at: CGPoint(x: frame.midX, y: frame.midY), color: Palette.text, ground: nil, context)
    }

    private func words(_ text: String, at: CGPoint, color: Color, ground: Color?, _ context: GraphicsContext) {
        // The server sized the boxes for letters of this height, whatever the system's text size.
        let laid = context.resolve(Text(text).font(.system(size: 12.5)).foregroundStyle(color))
        if let ground {
            let size = laid.measure(in: CGSize(width: CGFloat.infinity, height: .infinity))
            context.fill(
                Path(CGRect(x: at.x - size.width / 2, y: at.y - size.height / 2, width: size.width, height: size.height)),
                with: .color(ground)
            )
        }
        context.draw(laid, at: at, anchor: .center)
    }
}
