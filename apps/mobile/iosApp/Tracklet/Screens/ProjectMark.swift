@preconcurrency import Shared
import SwiftUI

/// The choice of a project's icon and colour.
struct MarkSheet: View {
    let state: ProjectState
    let model: ProjectViewModel
    @Environment(\.dismiss) private var dismiss

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 10), count: 6)

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 20) {
                    ProjectMark(icon: state.icon, color: state.color, size: 64, name: state.name)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Companions.shared.icons, id: \.self) { icon in
                            choice(LookNamesKt.lookName(choice: icon), chosen: icon == state.icon) {
                                model.icon(icon: icon)
                            } content: {
                                ProjectMark(icon: icon, color: state.color, size: 36)
                            }
                        }
                    }
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Companions.shared.swatches, id: \.self) { swatch in
                            choice(LookNamesKt.lookName(choice: swatch), chosen: swatch.lowercased() == state.color.lowercased(), round: true) {
                                model.color(color: swatch)
                            } content: {
                                Circle().fill(Color(server: swatch)).frame(width: 28, height: 28)
                            }
                        }
                    }
                    Button(String(localized: "phone.project.defaultIcon")) { model.icon(icon: nil) }
                }
                .padding()
            }
            .navigationTitle(String(localized: "phone.project.mark"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(String(localized: "phone.project.close")) { dismiss() } }
            }
        }
    }

    private func choice(
        _ name: String,
        chosen: Bool,
        round: Bool = false,
        action: @escaping () -> Void,
        @ViewBuilder content: () -> some View
    ) -> some View {
        let shape = round ? AnyShape(Circle()) : AnyShape(RoundedRectangle(cornerRadius: 12))
        return Button(action: action) {
            content()
                .frame(width: 48, height: 48)
                .overlay(shape.stroke(chosen ? Palette.accent : Color.secondary.opacity(0.3), lineWidth: chosen ? 2 : 1))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityAddTraits(chosen ? [.isSelected] : [])
    }
}
