@preconcurrency import Shared
import SwiftUI

/// The glyph of a workflow status, in its colour. `name` is what is read aloud.
struct StatusGlyph: View {
    let kind: StateKind
    var name = ""
    @ScaledMetric(relativeTo: .body) private var size = 17

    var body: some View {
        Image(image)
            .resizable()
            .frame(width: size, height: size)
            .foregroundStyle(tint)
            .accessibilityLabel(name)
            // Without a name it stands beside words that say it.
            .accessibilityHidden(name.isEmpty)
    }

    private var image: String {
        switch kind {
        case .backlog: "StatusBacklog"
        case .todo: "StatusTodo"
        case .started: "StatusProgress"
        case .done: "StatusDone"
        case .canceled: "StatusCanceled"
        }
    }

    private var tint: Color {
        switch kind {
        case .backlog: Palette.statusBacklog
        case .todo: Palette.statusTodo
        case .started: Palette.statusProgress
        case .done: Palette.statusDone
        case .canceled: Palette.statusCanceled
        }
    }
}

struct PriorityGlyph: View {
    let priority: Priority
    @ScaledMetric(relativeTo: .body) private var size = 15

    var body: some View {
        Image(image)
            .resizable()
            .frame(width: size, height: size)
            .foregroundStyle(priority == .urgent ? Palette.urgent : Palette.textTertiary)
            .accessibilityLabel(priority == .none ? "No priority" : "\(priority.name) priority")
    }

    private var image: String {
        switch priority {
        case .none: "PriorityNone"
        case .urgent: "PriorityUrgent"
        case .high: "PriorityHigh"
        case .medium: "PriorityMedium"
        case .low: "PriorityLow"
        }
    }
}

/// A person's initial on their colour: round for people, a rounded square for agents.
struct Avatar: View {
    let person: Person
    var base: CGFloat
    /// Grows with the text, up to what a row can still hold.
    @ScaledMetric(relativeTo: .body) private var scale: CGFloat = 1

    init(person: Person, size: CGFloat = 24) {
        self.person = person
        base = size
    }

    private var size: CGFloat { base * min(scale, 1.8) }

    var body: some View {
        Text(person.name.prefix(1).uppercased())
            .font(.system(size: size * 0.46, weight: .medium))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Color(server: person.color), in: shape)
            .accessibilityLabel(person.name)
    }

    private var shape: AnyShape {
        person.isAgent ? AnyShape(RoundedRectangle(cornerRadius: size * 0.25)) : AnyShape(Circle())
    }
}

/// A label's colour as a dot.
struct Dot: View {
    let color: Color

    init(_ hex: String) { color = Color(server: hex) }

    init(color: Color) { self.color = color }

    var body: some View {
        Circle().fill(color).frame(width: 10, height: 10)
    }
}

/// The system's symbol that stands for a property of an issue.
func symbol(of property: IssueProperty) -> String {
    switch property {
    case .status: "circle.dashed"
    case .priority: "chart.bar"
    case .assignee: "person.crop.circle"
    case .agent: "cpu"
    case .labels: "tag"
    case .project: "cube"
    case .cycle: "arrow.triangle.2.circlepath"
    case .milestone: "diamond"
    case .estimate: "triangle"
    case .due: "calendar"
    }
}

/// The system's symbol of what a row can be opened as.
func symbol(of kind: FavoriteKind) -> String {
    switch kind {
    case .project: "cube"
    case .view: "square.stack.3d.up"
    case .team: "person.2"
    case .issue: "circle.dashed"
    }
}
