/// The companions: a person's character and face on their colour, a project's icon on its tile.
/// Drawn from the vector parts in the asset catalog, as the other platforms draw them.

@preconcurrency import Shared
import SwiftUI
import UIKit

/// A colour from hue (degrees), saturation and lightness, as the design writes them.
private func hsl(_ hue: Double, _ saturation: Double, _ lightness: Double) -> Color {
    let wrapped = hue.truncatingRemainder(dividingBy: 360)
    let turn = (wrapped < 0 ? wrapped + 360 : wrapped) / 360
    let value = lightness + saturation * min(lightness, 1 - lightness)
    let spread = value == 0 ? 0 : 2 * (1 - lightness / value)
    return Color(hue: turn, saturation: spread, brightness: value)
}

/// The hue of a `#rrggbb`, or a neutral blue-grey for none.
private func hue(of hex: String) -> Double {
    guard hex.count == 7 else { return 230 }
    var hue: CGFloat = 0
    var saturation: CGFloat = 0
    var brightness: CGFloat = 0
    var alpha: CGFloat = 0
    UIColor(Color(server: hex)).getHue(&hue, saturation: &saturation, brightness: &brightness, alpha: &alpha)
    return Double(hue) * 360
}

/// A person's character and face on their colour: round for people, a rounded square for agents.
struct Avatar: View {
    let person: Person
    var base: CGFloat
    /// Grows with the text, up to what a row can still hold.
    @ScaledMetric(relativeTo: .body) private var scale: CGFloat = 1

    init(person: Person, size: CGFloat = 24) {
        self.person = person
        base = size
    }

    var body: some View {
        CompanionFigure(
            character: person.look.character,
            face: person.look.face,
            color: person.color,
            agent: person.isAgent,
            size: base * min(scale, 1.8)
        )
        .accessibilityElement()
        .accessibilityLabel(person.name)
    }
}

/// The figure as it is drawn from its parts, which the picker shows before anything is saved.
struct CompanionFigure: View {
    let character: String
    let face: String
    let color: String
    var agent = false
    var size: CGFloat = 24

    var body: some View {
        let tint = hue(of: color)
        ZStack {
            hsl(tint, 0.80, 0.88)
            Image("Companion-\(character)")
                .resizable()
                .renderingMode(.template)
                .foregroundStyle(hsl(tint, 0.72, 0.62))
            Image("Face-\(face)").resizable()
        }
        .frame(width: size, height: size)
        .clipShape(agent ? AnyShape(RoundedRectangle(cornerRadius: size * 0.28)) : AnyShape(Circle()))
    }
}

/// A project's mark: its icon, white on a tile of its colour. Hidden from VoiceOver unless `name`
/// is given: a project's name is mostly written beside it.
struct ProjectMark: View {
    let icon: String
    let color: String
    var size: CGFloat = 20
    var name: String?

    var body: some View {
        let tint = hue(of: color)
        let dull = color.count == 7 ? 1.0 : 0.2
        let tile = RoundedRectangle(cornerRadius: size * 0.3)
        Image("Symbol-\(icon)")
            .resizable()
            .renderingMode(.template)
            .foregroundStyle(.white)
            .padding(size * (1 - 0.6875) / 2)
            .frame(width: size, height: size)
            .background(
                LinearGradient(
                    colors: [hsl(tint, 0.78 * dull, 0.63), hsl(tint + 18, 0.70 * dull, 0.48)],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                ),
                in: tile
            )
            .accessibilityElement()
            .accessibilityLabel(name ?? "")
            .accessibilityHidden(name == nil)
    }
}
