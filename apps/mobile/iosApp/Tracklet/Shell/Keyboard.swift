/// A hardware keyboard, as on the desktop: the shared registry's keys (`Shortcuts`), sequences such
/// as `g i` included, answered by the screen in front. Every key the registry names is a key
/// command of the window (`KeyCatcher`), live only while the screen in front has a use for it, so
/// that the keyboard needs no view to hold the focus. A text field being typed in keeps its keys:
/// the system gives text input priority over key commands without Command. Keys with Command are
/// the menu bar's (`MenuBar.swift`).

import GameController
@preconcurrency import Shared
import SwiftUI

/// The shared registry of keys (`Shortcuts` in Kotlin, renamed where its name is taken).
typealias KeyRegistry = Shortcuts_

/// Only an iPad answers the keyboard and the pointer this way: an iPhone's screens and what they do
/// stay as they were.
var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

/// What the keyboard holds for one window: the screens that answer keys, the one in front last, a
/// sequence begun, and whether the shortcuts sheet is open.
@MainActor
@Observable
final class Keyboard {
    var helping = false
    private(set) var front: [Answering] = []
    /// The first key of a sequence was pressed: any key may be its second.
    private(set) var pending = false
    @ObservationIgnored private var handlers: [UUID: (Shared.Command) -> Bool] = [:]
    @ObservationIgnored private let sequencer = KeySequencer(shortcuts: KeyRegistry.shared.all, timeoutMillis: 1_000)

    struct Answering: Equatable {
        let id: UUID
        let scopes: [Scope]
    }

    /// The keyboard of the window in front, for Escape (`UIViewController.trackletEscape`).
    static weak var current: Keyboard?

    /// Every key the registry names without Command or Option, each once.
    static let chords: [Chord] = KeyRegistry.shared.all.flatMap(\.keys.chords).reduce(into: []) { all, chord in
        if !chord.primary, !chord.alt, !all.contains(chord) { all.append(chord) }
    }

    func appeared(_ screen: Answering) {
        // The window exists by now, which it may not when the app's first view appears.
        Self.current = self
        Self.catchEscape()
        front.removeAll { $0.id == screen.id }
        front.append(screen)
    }

    func gone(_ id: UUID) {
        front.removeAll { $0.id == id }
        handlers[id] = nil
    }

    /// What a screen does with a command, kept current as the screen is drawn again.
    func answer(_ id: UUID, with run: @escaping (Shared.Command) -> Bool) {
        handlers[id] = run
    }

    /// The scopes of every screen shown, the one in front first: on the iPad a list and the issue
    /// beside it both answer, as on the desktop.
    var scopes: [Scope] {
        front.reversed().flatMap(\.scopes).reduce(into: []) { all, scope in
            if !all.contains(scope) { all.append(scope) }
        }
    }

    /// The screens shown answer `command`, the one in front first; false when none does anything
    /// with it.
    func run(_ command: Shared.Command) -> Bool {
        front.reversed().contains { screen in handlers[screen.id]?(command) ?? false }
    }

    /// Whether `chord` means anything now, so that a key no one wants goes on to the system.
    func wants(_ chord: Chord) -> Bool {
        guard !front.isEmpty else { return false }
        if pending { return true }
        return KeyRegistry.shared.inScopes(scopes: scopes).contains { $0.keys.chords.first == chord }
    }

    func press(_ chord: Chord) {
        guard !front.isEmpty else { return }
        let now = Int64(Date.now.timeIntervalSince1970 * 1_000)
        switch onEnum(of: sequencer.press(chord: chord, scopes: scopes, typing: false, now: now)) {
        case .run(let found):
            pending = false
            _ = run(found.shortcut.command)
        case .pending:
            pending = true
        case .unhandled:
            pending = false
        }
    }

    /// The window went to the background: a sequence begun is forgotten.
    func reset() {
        sequencer.reset()
        pending = false
    }
}

/// The registry's keys as key commands of the window, each live only while the screen in front
/// wants it. Nothing of it is seen or read aloud.
struct KeyCatcher: View {
    @Environment(Keyboard.self) private var keyboard

    var body: some View {
        ZStack {
            ForEach(Keyboard.chords.indices, id: \.self) { index in
                let chord = Keyboard.chords[index]
                if let shortcut = chord.shortcut {
                    Button(chord.label(style: .apple)) {
                        if chord.key == "escape" { Keyboard.escaped() } else { keyboard.press(chord) }
                    }
                    .keyboardShortcut(shortcut)
                    .disabled(!keyboard.wants(chord))
                }
            }
        }
        .frame(width: 0, height: 0)
        .opacity(0)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

extension Keyboard {
    /// Escape as a key command of each window's root too, ahead of what the system does with it;
    /// and the watch of the modifiers a tap is made with (`HeldKeys`).
    /// A press seen both there and in `KeyCatcher` counts once (`escaped`).
    static func catchEscape() {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
        windows.forEach(ModifierWatch.watch)
        for root in windows.compactMap(\.rootViewController)
        where !(root.keyCommands ?? []).contains(where: { $0.action == #selector(UIViewController.trackletEscape) }) {
            let escape = UIKeyCommand(
                input: UIKeyCommand.inputEscape,
                modifierFlags: [],
                action: #selector(UIViewController.trackletEscape)
            )
            escape.wantsPriorityOverSystemBehavior = true
            root.addKeyCommand(escape)
        }
    }
}

extension Keyboard {
    @MainActor private static var lastEscape = Date.distantPast

    /// Escape on the screen in front, once per press, unless text is being typed or a sheet is
    /// over the screen: the sheet's Escape is its own, and the screen under it is left alone.
    @MainActor static func escaped() {
        guard Date.now.timeIntervalSince(lastEscape) > 0.15 else { return }
        lastEscape = .now
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
        guard !TextResponder.typing, !windows.contains(where: { $0.rootViewController?.presentedViewController != nil })
        else { return }
        let escape = Chord(key: "escape", primary: false, shift: false, alt: false)
        guard let keyboard = current, keyboard.wants(escape) else { return }
        keyboard.press(escape)
    }
}

/// Whether a text field or view is being typed in: its keys, Escape included, are its own.
@MainActor
enum TextResponder {
    private static weak var found: UIResponder?

    static var typing: Bool {
        found = nil
        UIApplication.shared.sendAction(#selector(UIResponder.trackletFind), to: nil, from: nil, for: nil)
        return found is UITextInput
    }

    fileprivate static func report(_ responder: UIResponder) { found = responder }
}

extension UIResponder {
    @objc fileprivate func trackletFind() { TextResponder.report(self) }
}

extension UIViewController {
    /// Escape, caught by `Keyboard.catchEscape`.
    @objc func trackletEscape() {
        Keyboard.escaped()
    }
}

/// The modifiers held for the last tap or click, for picking rows: a SwiftUI button does not say
/// them. The tap's own event carries them (`ModifierWatch`); the hardware keyboard is asked too.
@MainActor
enum HeldKeys {
    fileprivate static var tapped: UIKeyModifierFlags = []

    static var shift: Bool { tapped.contains(.shift) || held(.leftShift) || held(.rightShift) }
    static var command: Bool { tapped.contains(.command) || held(.leftGUI) || held(.rightGUI) }

    private static func held(_ key: GCKeyCode) -> Bool {
        GCKeyboard.coalesced?.keyboardInput?.button(forKeyCode: key)?.isPressed ?? false
    }
}

/// Sees every touch of a window before its buttons do, to note the modifiers it was made with, and
/// never recognizes anything itself.
private final class ModifierWatch: UIGestureRecognizer, UIGestureRecognizerDelegate {
    static func watch(_ window: UIWindow) {
        guard !(window.gestureRecognizers ?? []).contains(where: { $0 is ModifierWatch }) else { return }
        let watch = ModifierWatch(target: nil, action: nil)
        watch.cancelsTouchesInView = false
        watch.delaysTouchesBegan = false
        watch.delaysTouchesEnded = false
        watch.delegate = watch
        window.addGestureRecognizer(watch)
    }

    func gestureRecognizer(_ recognizer: UIGestureRecognizer, shouldReceive event: UIEvent) -> Bool {
        if event.type == .touches { HeldKeys.tapped = event.modifierFlags }
        return false
    }
}

extension Chord {
    /// The menu bar's form of this key; nil for one SwiftUI cannot name.
    var shortcut: KeyboardShortcut? {
        let named: KeyEquivalent? = switch key {
        case "enter": .return
        case "escape": .escape
        case "space": .space
        case "backspace": .delete
        case "tab": .tab
        case "up": .upArrow
        case "down": .downArrow
        case "left": .leftArrow
        case "right": .rightArrow
        case "home": .home
        case "end": .end
        case "pageup": .pageUp
        case "pagedown": .pageDown
        default: key.count == 1 ? KeyEquivalent(Character(key)) : nil
        }
        guard let named else { return nil }
        var modifiers: EventModifiers = []
        if primary { modifiers.insert(.command) }
        if shift { modifiers.insert(.shift) }
        if alt { modifiers.insert(.option) }
        return KeyboardShortcut(named, modifiers: modifiers)
    }
}

extension KeyRegistry {
    /// The key a menu shows for `command` in `scope`: one chord with Command or Option, since a
    /// menu's letter alone would fire while text is typed.
    func menuShortcut(_ command: Shared.Command, _ scope: Scope) -> KeyboardShortcut? {
        guard let keys = keysFor(command: command, scope: scope), keys.chords.count == 1,
              let chord = keys.chords.first, chord.primary || chord.alt
        else { return nil }
        return chord.shortcut
    }
}

extension FocusedValues {
    /// The places of the window, for the menu bar.
    @Entry var router: Router?
}

extension View {
    /// Answers the registry's keys of `scopes` while this screen is in front. `run` answers the
    /// screen's own commands; the window's (going places, a new issue, the shortcuts) are answered
    /// after it.
    @ViewBuilder
    func answeringKeys(_ scopes: [Scope], run: @escaping (Shared.Command) -> Bool) -> some View {
        if isPad {
            modifier(KeysAnswered(scopes: scopes + [.list, .app], run: run))
        } else {
            self
        }
    }
}

private struct KeysAnswered: ViewModifier {
    let scopes: [Scope]
    let run: (Shared.Command) -> Bool
    @Environment(Keyboard.self) private var keyboard
    @Environment(Router.self) private var router
    @State private var id = UUID()

    func body(content: Content) -> some View {
        // What the screen shows now is what its keys act on.
        keyboard.answer(id) { command in run(command) || router.run(command, keyboard: keyboard) }
        // (A list behind an issue thus answers what the issue does not, `Keyboard.run`.)
        return content
            .onAppear { keyboard.appeared(.init(id: id, scopes: scopes)) }
            // A list turned into a board answers other keys.
            .onChange(of: scopes) { keyboard.appeared(.init(id: id, scopes: scopes)) }
            .onDisappear { keyboard.gone(id) }
    }
}

extension Router {
    /// The window's own commands: going places, a new issue, settings and the shortcuts.
    func run(_ command: Shared.Command, keyboard: Keyboard) -> Bool {
        switch command {
        case .openHelp: keyboard.helping = true
        case .openSettings: configuring = true
        case .createIssue: compose()
        case .openPalette:
            guard wide else { return false }
            paletteShown = true
        case .openSearch: wide ? (spot = .search) : (selected = .search)
        case .goInbox: wide ? (spot = .inbox) : (selected = .inbox)
        case .goMyIssues: wide ? (spot = .myIssues) : (selected = .myIssues)
        case .goProjects: wide ? (spot = .projects) : show(.projects)
        case .goViews: wide ? (spot = .views) : show(.views)
        // The iPad's sidebar lists each team on its own; there is no place of them all.
        case .goTeam:
            guard !wide else { return false }
            show(.teams)
        case .goBack:
            guard canGoBack else { return false }
            if wide {
                stack(of: spot).wrappedValue.removeLast()
            } else {
                back()
            }
        default: return false
        }
        return true
    }

    /// Whether a page is open over the place in front.
    var canGoBack: Bool {
        wide ? !stack(of: spot).wrappedValue.isEmpty : !path(of: selected).wrappedValue.isEmpty
    }

    /// What only the switcher leads to, in front.
    func show(_ place: Behind) {
        behind = place
        path(of: .switcher).wrappedValue = []
        selected = .switcher
    }
}
