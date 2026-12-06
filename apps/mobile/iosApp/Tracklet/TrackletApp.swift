/// The app: it starts the shared code and shows sign-in, the tabs or that it must be updated.

@preconcurrency import Shared
import SwiftUI

@main
struct TrackletApp: App {
    @UIApplicationDelegateAdaptor private var push: PushAppDelegate
    @Environment(\.scenePhase) private var phase
    /// The hardware keyboard's sequences and the shortcuts sheet, for the views and the menu bar.
    @State private var keyboard = Keyboard()

    init() {
        BridgeKt.startTrackletOnIos(vault: KeychainVault(), device: UIDevice.current.name)
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(keyboard)
                // Mailed links, both the web addresses of the associated server and our scheme.
                .onOpenURL { url in _ = StartKt.openLink(address: url.absoluteString) }
        }
        .commands { MenuBar(keyboard: keyboard) }
        // In front the app follows the server's changes. A passing state (a system sheet, the
        // app switcher) changes nothing.
        .onChange(of: phase, initial: true) { _, now in
            switch now {
            case .active:
                // What was shared while the app was away.
                SharedFolderKt.receiveFromShareExtension()
                StartKt.appInFront(inFront: true)
                push.look()
            case .background:
                StartKt.appInFront(inFront: false)
                keyboard.reset()
            default: break
            }
        }
    }
}

/// The server offered at sign-in. Only a simulator can reach a development server on the Mac.
var defaultServer: String {
    #if DEBUG && targetEnvironment(simulator)
    "http://127.0.0.1:8098"
    #else
    "https://tracklet.tavren.app"
    #endif
}

/// Sign-in until someone is signed in, then the tabs.
struct RootView: View {
    @Environment(Keyboard.self) private var keyboard

    var body: some View {
        @Bindable var keyboard = keyboard
        screens
            .background { if isPad { KeyCatcher() } }
            .sheet(isPresented: $keyboard.helping) {
                ShortcutHelp { keyboard.helping = false }.tint(Palette.accent)
            }
            .task {
                for await chosen in Services.shared.appearance.theme {
                    show(chosen)
                }
            }
        .tint(Palette.accent)
        // Nothing of what was read stays after signing out.
        .task {
            for await state in Services.shared.session.state {
                if case .signedOut = onEnum(of: state) { Router.forget() }
            }
        }
    }

    private var screens: some View {
        Observed(Services.shared.session.updateRequired) { outdated in
            if outdated.boolValue {
                UpdateRequiredView()
            } else {
                Observed(Services.shared.session.state) { state in
                    switch onEnum(of: state) {
                    case .signedIn(let here):
                        // Another account or workspace starts with new screens. The iPad has the
                        // desktop app's sidebar; the phone, its tab bar.
                        if UIDevice.current.userInterfaceIdiom == .pad {
                            WideShell(visit: here.visit).id(here.visit)
                        } else {
                            MainTabs(visit: here.visit).id(here.visit)
                        }
                    case .restoring, .signedOut, .stalled:
                        EntryView()
                    }
                }
            }
        }
    }

    /// Set on the window, so that sheets follow too, and go back to the system's look when the
    /// choice does.
    private func show(_ theme: ThemeChoice) {
        let style: UIUserInterfaceStyle = switch theme {
        case .system: .unspecified
        case .light: .light
        case .dark: .dark
        }
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            for window in scene.windows {
                window.overrideUserInterfaceStyle = style
            }
        }
    }
}
