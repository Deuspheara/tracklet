@preconcurrency import Shared
import SwiftUI

/// Signing in: a welcome, the address, the code from the mail, and the question about a link
/// nobody asked for on this phone.
struct SignInView: View {
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.signIn()
        Observed(model.state) { state in
            NavigationStack {
                page(state, model)
                    .background(Palette.canvas)
                    .toolbar {
                        if state.confirm == nil, state.step != .welcome {
                            ToolbarItem(placement: .topBarLeading) {
                                Button(String(localized: "phone.back"), systemImage: "chevron.backward") {
                                    model.on(event: SignInEventBack.shared)
                                }
                            }
                        }
                    }
            }
        }
        .task { model.start(server: defaultServer) }
    }

    @ViewBuilder
    private func page(_ state: SignInState, _ model: SignInViewModel) -> some View {
        if let asked = state.confirm {
            ConfirmPage(asked: asked, state: state, model: model)
        } else {
            switch state.step {
            case .welcome: WelcomePage(state: state, model: model)
            case .email: EmailPage(state: state, model: model)
            case .code: CodePage(state: state, model: model)
            }
        }
    }
}

/// A page of sign-in: the content scrolling above the keyboard, the footer held at the bottom.
private struct SignInPage<Content: View, Footer: View>: View {
    var centred = false
    @ViewBuilder var content: Content
    @ViewBuilder var footer: Footer

    var body: some View {
        GeometryReader { space in
            ScrollView {
                VStack(spacing: 12) { content }
                    .frame(maxWidth: 420, minHeight: space.size.height, alignment: centred ? .center : .top)
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, 20)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 8) { footer }
                .frame(maxWidth: 420)
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
        }
        .multilineTextAlignment(.center)
    }
}

private struct Problem: View {
    let state: SignInState

    var body: some View {
        if let failure = state.failure {
            Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger).readOut(failure.words)
        }
    }
}

private struct WelcomePage: View {
    let state: SignInState
    let model: SignInViewModel

    var body: some View {
        SignInPage(centred: true) {
            AppMark(size: 128)
            Text(String(localized: "phone.welcome.greeting")).foregroundStyle(.secondary).padding(.top, 24)
            Text("Tracklet").font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
            // What happened before sign-in, such as the account being deleted.
            if let notice = state.notice {
                Text(notice).font(.subheadline).foregroundStyle(.secondary)
                    .multilineTextAlignment(.center).padding(.top, 16)
            }
            Problem(state: state)
        } footer: {
            MainButton(title: String(localized: "phone.welcome.start"), busy: state.busy) { model.on(event: SignInEventContinue.shared) }
        }
    }
}

private struct EmailPage: View {
    let state: SignInState
    let model: SignInViewModel
    @State private var email = ""
    @State private var server = ""
    @FocusState private var typing: Bool

    var body: some View {
        SignInPage {
            AppMark(size: 64)
            Text(String(localized: "auth.email.title"))
                .font(.title2.weight(.semibold))
                .accessibilityAddTraits(.isHeader)
            Text(String(localized: "phone.email.detail")).font(.subheadline).foregroundStyle(.secondary)
            TextField(String(localized: "auth.email.label"), text: $email)
                .textContentType(.emailAddress)
                .keyboardType(.emailAddress)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.go)
                .focused($typing)
                .onSubmit { model.on(event: SignInEventContinue.shared) }
                .onChange(of: email) { _, typed in
                    if typed != state.email { model.on(event: SignInEventEmailChanged(value: typed)) }
                }
                .fieldLook()
                .padding(.top, 8)
            Problem(state: state)
            MainButton(title: String(localized: "auth.email.submit"), busy: state.busy) {
                model.on(event: SignInEventContinue.shared)
            }
            .disabled(!state.canContinue)
            if state.devSignIn {
                Button(String(localized: "phone.email.noCode")) { model.on(event: SignInEventSignInWithoutCode.shared) }
                    .disabled(!state.canContinue || state.busy)
            }
            TermsLink(address: state.termsAddress)
            // In the page, so that it scrolls: held at the bottom it lay over the button above
            // once the keyboard left little room.
            serverChoice.padding(.top, 24)
        } footer: {
        }
        .onAppear {
            email = state.email
            server = state.server
            typing = true
        }
    }

    /// The server is named quietly: most people never change it.
    @ViewBuilder
    private var serverChoice: some View {
        if state.changingServer {
            TextField(String(localized: "phone.server.label"), text: $server)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .onChange(of: server) { _, typed in
                    if typed != state.server { model.on(event: SignInEventServerChanged(value: typed)) }
                }
                .fieldLook()
        } else {
            let host = state.server.split(separator: "://").last.map(String.init) ?? state.server
            Button(String(format: String(localized: "phone.server.chosen"), host)) {
                server = state.server
                model.on(event: SignInEventChangeServer.shared)
            }
            .font(.subheadline)
            .tint(.secondary)
        }
    }
}

private struct CodePage: View {
    let state: SignInState
    let model: SignInViewModel
    @State private var code = ""
    @FocusState private var typing: Bool

    var body: some View {
        SignInPage {
            AppMark(size: 64)
            Text(String(localized: "auth.code.title")).font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader)
            let words = String(localized: "phone.code.sentTo")
            Text("\(words)\n\(Text(verbatim: state.email).bold())")
                .font(.subheadline)
                .foregroundStyle(.secondary)
            field.padding(.top, 8)
            Problem(state: state)
            if !state.digitCodes {
                MainButton(title: String(localized: "phone.code.submit"), busy: state.busy) { model.on(event: SignInEventContinue.shared) }
                    .disabled(!state.canContinue)
            }
            resend.frame(minHeight: 44)
        } footer: {
            Button(String(localized: "phone.code.openMail")) {
                // Mail's own scheme: it opens the inbox.
                if let mail = URL(string: "message://") { UIApplication.shared.open(mail) }
            }
            .frame(minHeight: 44)
        }
        .onAppear {
            code = state.code
            typing = true
        }
        // A refused code is cleared, and a mailed link fills one in.
        .onChange(of: state.code) { _, kept in
            if kept != code { code = kept }
        }
    }

    private var field: some View {
        TextField(
            state.digitCodes ? String(localized: "phone.code.digits") : String(localized: "phone.code.label"),
            text: $code
        )
            .textContentType(.oneTimeCode)
            .keyboardType(state.digitCodes ? .numberPad : .asciiCapable)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .font(state.digitCodes ? .title.monospacedDigit() : .body)
            .multilineTextAlignment(.center)
            .focused($typing)
            .onSubmit { model.on(event: SignInEventContinue.shared) }
            .onChange(of: code) { _, typed in
                let kept = state.digitCodes ? String(typed.filter(\.isNumber).prefix(6)) : typed
                if kept != typed { code = kept }
                if kept != state.code { model.on(event: SignInEventCodeChanged(value: kept)) }
            }
            .fieldLook()
    }

    @ViewBuilder
    private var resend: some View {
        if state.busy && state.digitCodes {
            HStack(spacing: 8) {
                ProgressView()
                Text(String(localized: "phone.code.signingInNow")).font(.subheadline).foregroundStyle(.secondary)
            }
        } else if state.resendIn > 0 {
            Text(String(format: String(localized: "phone.code.resendIn"), String(format: "%02d", state.resendIn)))
                .font(.subheadline)
                .foregroundStyle(.secondary)
        } else {
            Button(String(localized: "phone.code.resend")) { model.on(event: SignInEventResend.shared) }.disabled(state.busy)
        }
    }
}

private struct ConfirmPage: View {
    let asked: LinkConfirmation
    let state: SignInState
    let model: SignInViewModel

    var body: some View {
        SignInPage(centred: true) {
            AppMark(size: 96)
            Text(String(localized: "phone.confirm.title")).font(.title2.weight(.semibold)).padding(.top, 16)
            Text(asked.email).fontWeight(.semibold)
            Text(String(localized: "phone.confirm.warning"))
                .font(.subheadline)
                .foregroundStyle(.secondary)
            Problem(state: state)
        } footer: {
            TermsLink(address: asked.termsAddress)
            MainButton(title: String(localized: "auth.signIn"), busy: state.busy) { model.on(event: SignInEventConfirmLink.shared) }
            Button(String(localized: "phone.confirm.cancel")) { model.on(event: SignInEventBack.shared) }
                .disabled(state.busy)
                .frame(minHeight: 44)
        }
    }
}

/// What signing in accepts, which opens where it can be read.
private struct TermsLink: View {
    let address: String

    var body: some View {
        if let url = URL(string: address) {
            Link(String(localized: "phone.terms.accept"), destination: url)
                .font(.footnote)
                .tint(.secondary)
                .frame(minHeight: 44)
        }
    }
}

private extension View {
    func fieldLook() -> some View {
        padding(.horizontal, 16)
            .frame(minHeight: 50)
            .background(Palette.input, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(Palette.borderStrong, lineWidth: 0.5))
    }
}
