@preconcurrency import Shared
import SwiftUI

/// What is said over whatever screen is shown: that the server would not take a change, which has
/// then been undone on the phone, and what a screen announced as it was left.
@MainActor
@Observable
final class Messages {
    private(set) var said: Announcement?
    @ObservationIgnored private var leaving: Task<Void, Never>?

    func listenForRefusals() async {
        for await refusal in Services.shared.sync.refusals {
            say(BridgeKt.plainAnnouncement(words: refusal.words))
        }
    }

    func listenForAnnouncements() async {
        for await announcement in Services.shared.announcements.all {
            say(announcement)
        }
    }

    /// Acted on elsewhere, it is over here too.
    func listenForAnswers() async {
        for await answered in Services.shared.announcements.answered where answered === said {
            said = nil
        }
    }

    func carryOut(_ shown: Announcement) {
        said = nil
        Task { try? await Services.shared.announcements.carryOut(shown: shown) }
    }

    private func say(_ announcement: Announcement) {
        said = announcement
        leaving?.cancel()
        // One that offers something to do stays long enough to be read and then pressed.
        let stays: Duration = announcement.action == nil ? .seconds(5) : .seconds(9)
        leaving = Task {
            try? await Task.sleep(for: stays)
            if !Task.isCancelled { said = nil }
        }
        UIAccessibility.post(notification: .announcement, argument: announcement.words)
    }
}

/// A note above the bar; on the iPad, a glass capsule in the window's corner.
struct ToastView: View {
    let messages: Messages
    var wide = false

    var body: some View {
        ZStack {
            if let said = messages.said {
                HStack(spacing: 12) {
                    Text(said.words).font(.subheadline)
                    if let action = said.action {
                        Button(action) { messages.carryOut(said) }
                            .font(.subheadline.weight(.semibold))
                    }
                }
                .padding(.horizontal, wide ? 20 : 16)
                .padding(.vertical, wide ? 14 : 12)
                .glassPanel(cornerRadius: wide ? 30 : 18)
                .padding(.horizontal, 20)
                // Clear of the tab bar; the iPad has none.
                .padding(.bottom, wide ? 20 : 64)
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.snappy, value: messages.said?.words)
    }
}
