@preconcurrency import Shared
import SwiftUI

/// Everything before someone is signed in: the kept session being taken up, why it could not be,
/// or sign-in.
struct EntryView: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.entry()
        Observed(model.state) { state in
            switch onEnum(of: state) {
            case .stalled(let stalled):
                Halt(title: String(localized: "phone.stalled.title"), words: stalled.failure.words) {
                    MainButton(title: String(localized: "phone.stalled.retry")) { model.retry() }
                    Button(String(localized: "phone.stalled.logOut")) { model.logOut() }
                }
            case .signedOut:
                SignInView()
            case .restoring, .signedIn:
                Starting()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.canvas)
    }
}

/// Over everything else once the server no longer answers a version this old.
struct UpdateRequiredView: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        Halt(
            title: String(localized: "phone.outdated.title"),
            words: String(localized: "phone.outdated.detail")
        ) {
            MainButton(title: String(localized: "phone.stalled.retry")) { owner.models.entry().checkAgain() }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.canvas)
    }
}

/// The launch screen carried on: the mark stays where the system drew it.
private struct Starting: View {
    @State private var slow = false

    var body: some View {
        ZStack {
            AppMark(size: 128)
            if slow { ProgressView().offset(y: 120) }
        }
        .task {
            try? await Task.sleep(for: .milliseconds(700))
            slow = true
        }
    }
}

struct AppMark: View {
    let size: CGFloat

    var body: some View {
        Image("LaunchLogo")
            .resizable()
            .scaledToFit()
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// The app cannot go on: what happened, and what can be done about it.
private struct Halt<Actions: View>: View {
    let title: String
    let words: String
    @ViewBuilder var actions: Actions

    var body: some View {
        VStack(spacing: 12) {
            AppMark(size: 72)
            Text(title).font(.title2.weight(.semibold)).padding(.top, 12).accessibilityAddTraits(.isHeader)
            Text(words).font(.subheadline).foregroundStyle(.secondary).padding(.bottom, 12)
            actions
        }
        .multilineTextAlignment(.center)
        .padding(20)
        .frame(maxWidth: 420)
    }
}

/// The one main thing a form does.
struct MainButton: View {
    let title: String
    var busy = false
    let action: () -> Void

    var body: some View {
        if #available(iOS 26.0, *) {
            button.buttonStyle(.glassProminent)
        } else {
            button.buttonStyle(.borderedProminent)
        }
    }

    private var button: some View {
        Button(action: action) {
            ZStack {
                Text(title).fontWeight(.semibold).opacity(busy ? 0 : 1)
                if busy { ProgressView() }
            }
            .frame(maxWidth: .infinity)
        }
        .controlSize(.large)
        .disabled(busy)
    }
}
