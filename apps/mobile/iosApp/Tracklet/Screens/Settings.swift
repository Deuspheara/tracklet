@preconcurrency import Shared
import SwiftUI

/// The settings, in the system's sheet.
struct SettingsScreen: View {
    @State private var owner = ScreenOwner()
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let model = owner.models.settings()
        Observed(model.state) { state in
            NavigationStack(path: path(state, model)) {
                MainPage(state: state, model: model)
                    .navigationTitle(SettingsPage.main.title)
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Close", systemImage: "xmark") { dismiss() }.tint(.primary)
                        }
                    }
                    .navigationDestination(for: SettingsPage.self) { page in
                        // Read again here: a pushed page is not drawn again by the one under it.
                        Observed(model.state) { state in
                            destination(page, state, model)
                        }
                        .navigationTitle(page == .licence ? state.licence?.name ?? page.title : page.title)
                    }
            }
        }
        .task { model.shown() }
        // Opened again, they open at their start.
        .onDisappear { model.go(page: .main) }
    }

    private func path(_ state: SettingsState, _ model: SettingsViewModel) -> Binding<[SettingsPage]> {
        Binding(
            get: {
                switch state.page {
                case .main: []
                case .licence: [.licences, .licence]
                default: [state.page]
                }
            },
            set: { model.go(page: $0.last ?? .main) }
        )
    }

    @ViewBuilder
    private func destination(_ page: SettingsPage, _ state: SettingsState, _ model: SettingsViewModel) -> some View {
        switch page {
        case .main: MainPage(state: state, model: model)
        case .notifications: NotificationsPage(state: state, model: model)
        case .devices: DevicesPage(state: state, model: model)
        case .licences: LicencesPage(state: state, model: model)
        case .licence: LicencePage(state: state)
        case .deleteAccount: DeleteAccountPage(state: state, model: model)
        }
    }
}

private struct FailureLine: View {
    let state: SettingsState

    var body: some View {
        if let failure = state.failure {
            Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger)
        }
    }
}

private struct MainPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    var body: some View {
        let signed = state.signed
        Form {
            Section {
                VStack(alignment: .leading, spacing: 2) {
                    Text(signed.name).fontWeight(.semibold)
                    Text(signed.email).font(.subheadline).foregroundStyle(.secondary)
                }
                if signed.workspaces.count > 1 {
                    Picker("Workspace", selection: workspace) {
                        ForEach(signed.workspaces) { Text($0.name).tag($0.id) }
                    }
                } else {
                    LabeledContent("Workspace", value: signed.workspace?.name ?? "")
                }
            }
            Section {
                Button {
                    model.go(page: .notifications)
                } label: {
                    deeper("Notifications", value: mailed)
                }
                Picker("Display", selection: theme) {
                    Text("Automatic").tag(ThemeChoice.system)
                    Text("Light").tag(ThemeChoice.light)
                    Text("Dark").tag(ThemeChoice.dark)
                }
                Button {
                    model.go(page: .devices)
                } label: {
                    deeper("Signed-in devices")
                }
            }
            Section {
                if let address = signed.webAddress, let url = URL(string: address) {
                    Link("Open in the browser", destination: url).tint(.primary)
                }
                if let url = URL(string: signed.supportAddress) {
                    Link("Help and support", destination: url).tint(.primary)
                }
                if let url = URL(string: signed.privacyAddress) {
                    Link("Privacy policy", destination: url).tint(.primary)
                }
                Button {
                    model.go(page: .licences)
                } label: {
                    deeper("Licences")
                }
            }
            if let on = state.crashReports?.boolValue {
                Section {
                    Toggle(CrashWords.shared.SWITCH, isOn: Binding(get: { on }, set: { model.crashReports(on: $0) }))
                } footer: {
                    Text(CrashWords.shared.NOTE)
                }
            }
            Section {
                Button(logOut, systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) {
                    model.signOut()
                }
                Button {
                    model.go(page: .deleteAccount)
                } label: {
                    deeper("Delete account")
                }
                FailureLine(state: state)
            } footer: {
                Text("Tracklet \(signed.version)\n\(signed.server.split(separator: "://").last.map(String.init) ?? "")")
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(.top, 16)
            }
        }
        // Rows to press read as rows, not as links.
        .tint(.primary)
    }

    private var mailed: String {
        guard let mail = state.mail else { return "" }
        return mail.enabled ? "Email on" : "Email off"
    }

    private var logOut: String {
        switch state.waiting {
        case 0: "Log out"
        case 1: "Log out and lose 1 unsent change"
        default: "Log out and lose \(state.waiting) unsent changes"
        }
    }

    private var workspace: Binding<String> {
        Binding(
            get: { state.signed.workspace?.id ?? "" },
            set: { chosen in
                if let workspace = state.signed.workspaces.first(where: { $0.id == chosen }) {
                    model.switchTo(workspace: workspace)
                }
            }
        )
    }

    private var theme: Binding<ThemeChoice> {
        Binding(get: { state.theme }, set: { model.display(theme: $0) })
    }

    private func deeper(_ title: String, value: String = "") -> some View {
        HStack {
            Text(title).foregroundStyle(.primary)
            Spacer()
            Text(value).foregroundStyle(.secondary)
            Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
        }
        .contentShape(Rectangle())
    }
}

/// The mail choices are the web's: what arrives in the inbox that is also mailed.
private struct NotificationsPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    var body: some View {
        Form {
            phone
            slack
            if let mail = state.mail {
                Section {
                    Toggle(isOn: Binding(get: { mail.enabled }, set: { _ in model.mail(prefs: toggled(mail, enabled: true)) })) {
                        Text("Email notifications")
                        Text(state.signed.email)
                    }
                    Toggle(isOn: Binding(get: { mail.digest }, set: { _ in model.mail(prefs: toggled(mail, digest: true)) })) {
                        Text("Gather into digests")
                        Text("Fewer mails, sent after a while; the less urgent wait longer.")
                    }
                    .disabled(!mail.enabled)
                } header: {
                    if state.push != .unavailable { Text("By email") }
                } footer: {
                    Text("Everything arrives in your inbox. Choose what is also mailed to you.")
                }
                Section("What to mail") {
                    ForEach(PageWordsKt.noticeChoices, id: \.kind) { choice in
                        Toggle(isOn: Binding(
                            get: { mail.mails(kind: choice.kind) },
                            set: { _ in model.mail(prefs: mail.toggled(kind: choice.kind)) }
                        )) {
                            Text(choice.title)
                            Text(choice.detail)
                        }
                        .disabled(!mail.enabled)
                    }
                }
                FailureLine(state: state)
            } else {
                Text(state.failure?.words ?? "Loading…").foregroundStyle(.secondary)
            }
        }
    }

    private func toggled(_ mail: MailPrefs, enabled: Bool = false, digest: Bool = false) -> MailPrefs {
        MailPrefs(
            enabled: enabled ? !mail.enabled : mail.enabled,
            digest: digest ? !mail.digest : mail.digest,
            kinds: mail.kinds
        )
    }

    /// What reaches the person in Slack, once Slack is connected to the workspace.
    @ViewBuilder
    private var slack: some View {
        if let pushed = state.pushed, let slack = pushed.slack {
            Section(SlackWords.shared.TITLE) {
                if slack.linked {
                    Toggle(isOn: Binding(
                        get: { slack.on },
                        set: { _ in model.pushed(prefs: pushed.doCopy(kinds: pushed.kinds, slack: slack.switched())) }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(SlackWords.shared.SWITCH)
                            Text(SlackWords.shared.linked(account: slack.account)).font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                } else {
                    Text(SlackWords.shared.UNLINKED).foregroundStyle(.secondary)
                }
            }
        }
    }

    /// What this phone is told at once, on a server that pushes.
    @ViewBuilder
    private var phone: some View {
        if state.push != .unavailable {
            Section("On this phone") {
                if state.push == .unasked {
                    Button("Turn on push notifications") { model.turnOnPush() }
                } else if state.push == .denied {
                    Text("Notifications are turned off in the phone's settings.").foregroundStyle(.secondary)
                } else if let pushed = state.pushed {
                    ForEach(PageWordsKt.noticeChoices, id: \.kind) { choice in
                        Toggle(choice.title, isOn: Binding(
                            get: { pushed.pushes(kind: choice.kind) },
                            set: { _ in model.pushed(prefs: pushed.toggled(kind: choice.kind)) }
                        ))
                    }
                } else {
                    Text("Loading…").foregroundStyle(.secondary)
                }
            }
        }
    }
}

private struct DevicesPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    var body: some View {
        Form {
            if let devices = state.devices {
                ForEach(devices) { device in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(device.name.isEmpty ? "Browser or desktop" : device.name)
                            Text(detail(of: device)).font(.footnote).foregroundStyle(.secondary)
                        }
                        Spacer()
                        if !device.current {
                            Button("Sign out", role: .destructive) { model.signOutDevice(device: device) }
                                .buttonStyle(.borderless)
                        }
                    }
                }
                FailureLine(state: state)
            } else {
                Text(state.failure?.words ?? "Loading…").foregroundStyle(.secondary)
                if state.failure != nil { Button("Try again") { model.loadDevices() } }
            }
        }
    }

    private func detail(of device: Device) -> String {
        if device.current { return "This phone" }
        return "Last used \(Times.shared.ago(at: device.usedAt?.int64Value ?? device.createdAt))"
    }
}

/// What the app is built with, and under which terms. The build puts the list in the app
/// (`apps/mobile/licences/README.md`).
private struct LicencesPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    var body: some View {
        Form {
            ForEach(Array(state.licences.libraries.enumerated()), id: \.offset) { _, library in
                Button {
                    model.read(library: library)
                } label: {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(library.name)
                            Text(library.licence).font(.subheadline).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Image(systemName: "chevron.forward").font(.footnote.weight(.semibold))
                            .foregroundStyle(.tertiary)
                            .accessibilityHidden(true)
                    }
                    .contentShape(.rect)
                }
                .tint(.primary)
            }
        }
        .task {
            guard let url = Bundle.main.url(forResource: "licences", withExtension: "json"),
                  let json = try? String(contentsOf: url, encoding: .utf8)
            else { return }
            model.licencesRead(json: json)
        }
    }
}

/// One licence, whole, with what it covers.
private struct LicencePage: View {
    let state: SettingsState

    var body: some View {
        if let library = state.licence {
            ScrollView {
                // A paragraph at a time: some of these run to many screens.
                LazyVStack(alignment: .leading, spacing: 12) {
                    Text(([library.licence] + [library.parts.joined(separator: ", ")])
                        .filter { !$0.isEmpty }.joined(separator: "\n"))
                        .foregroundStyle(.secondary)
                    ForEach(Array(paragraphs(of: library).enumerated()), id: \.offset) { _, paragraph in
                        Text(paragraph)
                    }
                }
                .font(.footnote)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding()
            }
        }
    }

    private func paragraphs(of library: ShippedLibrary) -> [String] {
        state.licences.textOf(library: library).components(separatedBy: "\n\n")
    }
}
