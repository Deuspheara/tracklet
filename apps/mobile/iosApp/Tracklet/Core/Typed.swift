/// Text fields that keep their own words while the screen's state catches up.

import SwiftUI

extension View {
    /// Keeps a field's words in the field. Each change is written to the screen's state, and the
    /// field takes the state's words only when something else changed them: what the screen says
    /// of earlier keystrokes arrives late, and must not undo the later ones.
    func typed(_ words: Binding<String>, kept: String, write: @escaping (String) -> Void) -> some View {
        modifier(Typed(words: words, kept: kept, write: write))
    }
}

private struct Typed: ViewModifier {
    @Binding var words: String
    let kept: String
    let write: (String) -> Void
    /// What was written and not yet said back.
    @State private var sent: [String] = []
    /// The words last taken from the state, which need no writing.
    @State private var taken: String?

    func body(content: Content) -> some View {
        content
            .onAppear {
                taken = kept
                words = kept
            }
            .onChange(of: words) { _, now in
                if now == taken {
                    taken = nil
                    return
                }
                taken = nil
                sent.append(now)
                write(now)
            }
            .onChange(of: kept) { _, now in
                if let echo = sent.firstIndex(of: now) {
                    sent.removeFirst(echo + 1)
                } else if now != words {
                    sent.removeAll()
                    taken = now
                    words = now
                }
            }
    }
}
