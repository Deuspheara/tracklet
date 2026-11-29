@preconcurrency import Shared
import SwiftUI

/// The shared view models of one screen: made when first asked for, ended when the screen goes.
final class ScreenOwner: @unchecked Sendable {
    let models = ScreenModels()

    deinit {
        let held = models
        DispatchQueue.main.async { held.close() }
    }
}

/// What a shared state flow says, drawn again each time it changes.
struct Observed<Value: AnyObject, Content: View>: View {
    private let flow: SkieSwiftStateFlow<Value>
    private let content: (Value) -> Content
    @State private var latest: Value?

    init(_ flow: SkieSwiftStateFlow<Value>, @ViewBuilder content: @escaping (Value) -> Content) {
        self.flow = flow
        self.content = content
    }

    var body: some View {
        content(latest ?? flow.value)
            .task {
                for await value in flow {
                    latest = value
                }
            }
    }
}

extension View {
    /// Calls `ask` each time the screen comes in front, so that what it keeps does not grow old.
    func askingAgain(_ ask: @escaping () -> Void) -> some View {
        modifier(AskingAgain(ask: ask))
    }
}

private struct AskingAgain: ViewModifier {
    let ask: () -> Void
    @Environment(\.scenePhase) private var phase
    @State private var shown = false

    func body(content: Content) -> some View {
        content
            .onAppear {
                shown = true
                ask()
            }
            .onDisappear { shown = false }
            .onChange(of: phase) { _, now in
                if now == .active, shown { ask() }
            }
    }
}
