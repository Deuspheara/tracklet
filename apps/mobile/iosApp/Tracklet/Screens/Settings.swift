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
                            Button(String(localized: "phone.settings.close"), systemImage: "xmark") { dismiss() }.tint(.primary)
                        }
                    }
                    .navigationDestination(for: SettingsPage.self) { page in
                        // Read again here: a pushed page is not drawn again by the one under it.
                        Observed(model.state) { state in
                            destination(page, state, model)
                        }
                        .navigationTitle(heading(of: page, state))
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

    private func heading(of page: SettingsPage, _ state: SettingsState) -> String {
        switch page {
        case .licence: state.licence?.name ?? page.title
        default: page.title
        }
    }

    @ViewBuilder
    private func destination(_ page: SettingsPage, _ state: SettingsState, _ model: SettingsViewModel) -> some View {
        switch page {
        case .main: MainPage(state: state, model: model)
        case .avatar: AvatarPage(state: state, model: model)
        case .notifications: NotificationsPage(state: state, model: model)
        case .subscription: SubscriptionPage(state: state)
        case .devices: DevicesPage(state: state, model: model)
        case .blocked: BlockedPage(state: state, model: model)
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
            Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
        }
    }
}

private struct MainPage: View {
    let state: SettingsState
    let model: SettingsViewModel
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let signed = state.signed
        Form {
            Section {
                if let me = state.me {
                    Button {
                        model.go(page: .avatar)
                    } label: {
                        // The picture goes above at the largest sizes, so the address keeps the width.
                        let layout = textSize.isAccessibilitySize
                            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8))
                            : AnyLayout(HStackLayout(spacing: 12))
                        layout {
                            Avatar(person: me, size: 44)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(signed.name).fontWeight(.semibold)
                                Text(signed.email).font(.subheadline).foregroundStyle(.secondary)
                            }
                            if !textSize.isAccessibilitySize {
                                Spacer(minLength: 0)
                                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
                            }
                        }
                    }
                    .tint(.primary)
                } else {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(signed.name).fontWeight(.semibold)
                        Text(signed.email).font(.subheadline).foregroundStyle(.secondary)
                    }
                }
                if signed.workspaces.count > 1 {
                    Picker(String(localized: "phone.settings.workspace"), selection: workspace) {
                        ForEach(signed.workspaces) { Text($0.name).tag($0.id) }
                    }
                } else {
                    Paired {
                        Text(String(localized: "phone.settings.workspace"))
                    } second: {
                        Text(signed.workspace?.name ?? "").foregroundStyle(.secondary)
                    }
                }
            }
            Section(String(localized: "phone.settings.preferences")) {
                Button {
                    model.go(page: .notifications)
                } label: {
                    deeper(String(localized: "phone.settings.notifications"), value: mailed, icon: "bell.fill", color: .red)
                }
                if let plan = state.plan {
                    Button {
                        model.go(page: .subscription)
                    } label: {
                        deeper(String(localized: "phone.settings.subscription"), value: tierName(plan.tier), icon: "creditcard.fill", color: .green)
                    }
                }
                Picker(selection: theme) {
                    Text(String(localized: "phone.settings.themeAuto")).tag(ThemeChoice.system)
                    Text(String(localized: "phone.settings.themeLight")).tag(ThemeChoice.light)
                    Text(String(localized: "phone.settings.themeDark")).tag(ThemeChoice.dark)
                } label: {
                    tiled(String(localized: "phone.settings.display"), "circle.lefthalf.filled", .indigo)
                }
                Button {
                    model.go(page: .devices)
                } label: {
                    deeper(String(localized: "phone.settings.devices"), icon: "iphone", color: .blue)
                }
                Button {
                    model.go(page: .blocked)
                } label: {
                    deeper(String(localized: "phone.blocked.title"), icon: "hand.raised.fill", color: .orange)
                }
            }
            Section(String(localized: "phone.settings.about")) {
                if let address = signed.webAddress, let url = URL(string: address) {
                    Link(destination: url) { tiled(String(localized: "phone.settings.openBrowser"), "safari.fill", .blue) }.tint(.primary)
                }
                if let url = URL(string: signed.supportAddress) {
                    Link(destination: url) { tiled(String(localized: "phone.settings.help"), "questionmark", .teal) }.tint(.primary)
                }
                if let url = URL(string: signed.privacyAddress) {
                    Link(destination: url) { tiled(String(localized: "phone.settings.privacy"), "lock.fill", .gray) }.tint(.primary)
                }
                if let url = URL(string: signed.termsAddress) {
                    Link(destination: url) { tiled(String(localized: "phone.settings.terms"), "doc.text.fill", .gray) }.tint(.primary)
                }
                Button {
                    model.go(page: .licences)
                } label: {
                    deeper(String(localized: "phone.settings.licences"), icon: "book.closed.fill", color: .gray)
                }
            }
            if let on = state.crashReports?.boolValue {
                Section {
                    Toggle(CrashWords.shared.toggle, isOn: Binding(get: { on }, set: { model.crashReports(on: $0) }))
                } footer: {
                    Text(CrashWords.shared.note)
                }
            }
            Section {
                // Changes not yet sent are lost with the session, so that is asked twice.
                if state.waiting == 0 {
                    Button(logOut, systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) {
                        model.signOut()
                    }
                } else {
                    AskedButton(words: logOut) {
                        model.signOut()
                    } label: {
                        SwiftUI.Label(logOut, systemImage: "rectangle.portrait.and.arrow.right")
                    }
                }
                Button {
                    model.go(page: .deleteAccount)
                } label: {
                    deeper(String(localized: "phone.settings.deleteAccount"))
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
        return mail.enabled
            ? String(localized: "phone.settings.emailOn")
            : String(localized: "phone.settings.emailOff")
    }

    private var logOut: String {
        state.waiting == 0
            ? SharedWords.shared.logOutNow
            : SharedWords.shared.logOutUnsent(count: state.waiting)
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

    /// A row's title behind its symbol on a coloured tile.
    private func tiled(_ title: String, _ icon: String, _ color: Color) -> some View {
        HStack(spacing: 12) {
            Image(systemName: icon)
                .font(.footnote.weight(.semibold))
                .foregroundStyle(.white)
                .frame(width: 29, height: 29)
                .background(color.gradient, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .accessibilityHidden(true)
            Text(title).foregroundStyle(.primary)
        }
    }

    private func deeper(_ title: String, value: String = "", icon: String? = nil, color: Color = .gray) -> some View {
        HStack {
            Paired {
                if let icon {
                    tiled(title, icon, color)
                } else {
                    Text(title).foregroundStyle(.primary)
                }
            } second: {
                if !value.isEmpty { Text(value).foregroundStyle(.secondary) }
            }
            Image(systemName: "chevron.forward").font(.footnote.weight(.semibold)).foregroundStyle(.tertiary)
        }
        .contentShape(Rectangle())
    }
}

private func tierName(_ tier: AccountPlan.Tier) -> String {
    switch tier {
    case .individual: String(localized: "phone.settings.planIndividual")
    case .team: String(localized: "phone.settings.planTeam")
    default: String(localized: "phone.settings.planFree")
    }
}

/// The account's plan and what is left of it, to read only.
private struct SubscriptionPage: View {
    let state: SettingsState

    var body: some View {
        Form {
            if let plan = state.plan {
                Section {
                    row(String(localized: "phone.settings.plan"), tierName(plan.tier))
                    row(String(localized: "phone.settings.creditsLeft"), plan.creditsLeft.formatted(.number.grouping(.never)))
                    row(String(localized: "phone.settings.creditsMonthly"), plan.monthlyCredits.formatted(.number.grouping(.never)))
                    row(String(localized: "phone.settings.storage"), stored(plan))
                }
            }
        }
    }

    private func stored(_ plan: AccountPlan) -> String {
        let used = PageWordsKt.fileSize(bytes: plan.storageUsed)
        guard let limit = plan.storageLimit?.int64Value else { return used }
        return String(format: String(localized: "phone.settings.storageOf"), used, PageWordsKt.fileSize(bytes: limit))
    }

    private func row(_ title: String, _ value: String) -> some View {
        Paired {
            Text(title)
        } second: {
            Text(value).foregroundStyle(.secondary)
        }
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
                        Text(String(localized: "phone.settings.mail"))
                        Text(state.signed.email)
                    }
                    Toggle(isOn: Binding(get: { mail.digest }, set: { _ in model.mail(prefs: toggled(mail, digest: true)) })) {
                        Text(String(localized: "phone.settings.digest"))
                        Text(String(localized: "phone.settings.digestDetail"))
                    }
                    .disabled(!mail.enabled)
                } header: {
                    if state.push != .unavailable { Text(String(localized: "phone.settings.byEmail")) }
                } footer: {
                    Text(String(localized: "phone.settings.mailIntro"))
                }
                Section(String(localized: "phone.settings.kinds")) {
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
                Text(state.failure?.words ?? String(localized: "phone.settings.loading")).foregroundStyle(.secondary)
                if state.failure != nil { Button(String(localized: "phone.settings.tryAgain")) { model.go(page: .notifications) } }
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
                            Text(SlackWords.shared.toggle)
                            Text(SlackWords.shared.linked(account: slack.account)).font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                } else {
                    Text(SlackWords.shared.unlinked).foregroundStyle(.secondary)
                }
            }
        }
    }

    /// What this phone is told at once, on a server that pushes.
    @ViewBuilder
    private var phone: some View {
        if state.push != .unavailable {
            Section(String(localized: "phone.settings.onPhone")) {
                if state.push == .unasked {
                    Button(String(localized: "phone.settings.turnOnPush")) { model.turnOnPush() }
                } else if state.push == .denied {
                    Text(String(localized: "phone.settings.pushDenied")).foregroundStyle(.secondary)
                } else if let pushed = state.pushed {
                    ForEach(PageWordsKt.noticeChoices, id: \.kind) { choice in
                        Toggle(choice.title, isOn: Binding(
                            get: { pushed.pushes(kind: choice.kind) },
                            set: { _ in model.pushed(prefs: pushed.toggled(kind: choice.kind)) }
                        ))
                    }
                } else {
                    Text(String(localized: "phone.settings.loading")).foregroundStyle(.secondary)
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
                            Text(device.name.isEmpty ? String(localized: "phone.settings.browserDevice") : device.name)
                            Text(detail(of: device)).font(.footnote).foregroundStyle(.secondary)
                        }
                        Spacer()
                        if !device.current {
                            AskedButton(words: String(localized: "phone.settings.signOut")) {
                                model.signOutDevice(device: device)
                            } label: {
                                Text(String(localized: "phone.settings.signOut"))
                            }
                                .buttonStyle(.borderless)
                        }
                    }
                }
                FailureLine(state: state)
            } else {
                Text(state.failure?.words ?? String(localized: "phone.settings.loading")).foregroundStyle(.secondary)
                if state.failure != nil { Button(String(localized: "phone.settings.tryAgain")) { model.loadDevices() } }
            }
        }
    }

    private func detail(of device: Device) -> String {
        if device.current { return String(localized: "phone.settings.thisPhone") }
        let used = Times.shared.ago(at: device.usedAt?.int64Value ?? device.createdAt)
        return String(format: String(localized: "phone.settings.lastUsed"), used)
    }
}

private struct BlockedPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    var body: some View {
        Form {
            if let blocked = state.blocked {
                if blocked.isEmpty {
                    Text(String(localized: "phone.blocked.empty")).foregroundStyle(.secondary)
                }
                ForEach(blocked, id: \.id) { person in
                    HStack {
                        Text(person.name)
                        Spacer()
                        Button(String(localized: "phone.blocked.unblock")) { model.unblock(person: person) }
                            .buttonStyle(.borderless)
                    }
                }
                FailureLine(state: state)
            } else {
                Text(state.failure?.words ?? String(localized: "phone.settings.loading")).foregroundStyle(.secondary)
                if state.failure != nil { Button(String(localized: "phone.settings.tryAgain")) { model.loadBlocked() } }
            }
        }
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

/// Where a person chooses the character, the face and the colour they are drawn with.
private struct AvatarPage: View {
    let state: SettingsState
    let model: SettingsViewModel

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 10), count: 6)

    var body: some View {
        ScrollView {
            if let me = state.me {
                VStack(alignment: .leading, spacing: 20) {
                    CompanionFigure(
                        character: me.look.character,
                        face: me.look.face,
                        color: me.color,
                        agent: me.isAgent,
                        size: 96
                    )
                    .frame(maxWidth: .infinity)
                    .accessibilityLabel(me.name)
                    Text(String(localized: "phone.settings.character")).font(.footnote).foregroundStyle(.secondary)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Companions.shared.characters, id: \.self) { character in
                            let look = AvatarLook(character: character, face: me.look.face)
                            choice(LookNamesKt.lookName(choice: character), chosen: me.look.character == character) {
                                model.avatar(look: look, color: nil)
                            } content: {
                                CompanionFigure(character: character, face: me.look.face, color: me.color, size: 40)
                            }
                        }
                    }
                    Text(String(localized: "phone.settings.face")).font(.footnote).foregroundStyle(.secondary)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Companions.shared.faces, id: \.self) { face in
                            let look = AvatarLook(character: me.look.character, face: face)
                            choice(LookNamesKt.lookName(choice: face), chosen: me.look.face == face) {
                                model.avatar(look: look, color: nil)
                            } content: {
                                CompanionFigure(character: me.look.character, face: face, color: me.color, size: 40)
                            }
                        }
                    }
                    Text(String(localized: "phone.settings.colour")).font(.footnote).foregroundStyle(.secondary)
                    LazyVGrid(columns: columns, spacing: 10) {
                        ForEach(Companions.shared.swatches, id: \.self) { swatch in
                            choice(LookNamesKt.lookName(choice: swatch), chosen: swatch.lowercased() == me.color.lowercased(), round: true) {
                                model.avatar(look: me.look, color: swatch)
                            } content: {
                                Circle().fill(Color(server: swatch)).frame(width: 30, height: 30)
                            }
                        }
                    }
                    Button(String(localized: "phone.settings.defaultAvatar")) { model.avatar(look: nil, color: nil) }
                        .frame(maxWidth: .infinity)
                    FailureLine(state: state)
                }
                .padding()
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
