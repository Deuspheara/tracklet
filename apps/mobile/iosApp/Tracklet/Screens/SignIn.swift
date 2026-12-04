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
                                Button("Back", systemImage: "chevron.backward") {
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
            Text(failure.words).font(.subheadline).foregroundStyle(Palette.danger)
        }
    }
}

private struct WelcomePage: View {
    let state: SignInState
    let model: SignInViewModel

    var body: some View {
        SignInPage(centred: true) {
            AppMark(size: 128)
            Text("Welcome to").foregroundStyle(.secondary).padding(.top, 24)
            Text("Tracklet").font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
            // What happened before sign-in, such as the account being deleted.
            if let notice = state.notice {
                Text(notice).font(.subheadline).foregroundStyle(.secondary)
                    .multilineTextAlignment(.center).padding(.top, 16)
            }
            Problem(state: state)
        } footer: {
            MainButton(title: "Get started", busy: state.busy) { model.on(event: SignInEventContinue.shared) }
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
            Text("What’s your email address?")
                .font(.title2.weight(.semibold))
                .accessibilityAddTraits(.isHeader)
            Text("We’ll mail you a code to sign in with.").font(.subheadline).foregroundStyle(.secondary)
            TextField("Email address", text: $email)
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
            MainButton(title: "Continue with email", busy: state.busy) {
                model.on(event: SignInEventContinue.shared)
            }
            .disabled(!state.canContinue)
            if state.devSignIn {
                Button("Sign in without a code") { model.on(event: SignInEventSignInWithoutCode.shared) }
                    .disabled(!state.canContinue || state.busy)
            }
        } footer: {
            serverChoice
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
            TextField("Server address", text: $server)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .onChange(of: server) { _, typed in
                    if typed != state.server { model.on(event: SignInEventServerChanged(value: typed)) }
                }
                .fieldLook()
        } else {
            Button("Server: \(state.server.split(separator: "://").last.map(String.init) ?? state.server)") {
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
            Text("Check your email").font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader)
            Text("Enter the code we sent to\n**\(state.email)**")
                .font(.subheadline)
                .foregroundStyle(.secondary)
            field.padding(.top, 8)
            Problem(state: state)
            if !state.digitCodes {
                MainButton(title: "Log in", busy: state.busy) { model.on(event: SignInEventContinue.shared) }
                    .disabled(!state.canContinue)
            }
            resend.frame(minHeight: 44)
        } footer: {
            Button("Open mail app") {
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
        TextField(state.digitCodes ? "6-digit code" : "Login code", text: $code)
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
                Text("Signing in…").font(.subheadline).foregroundStyle(.secondary)
            }
        } else if state.resendIn > 0 {
            Text("Resend code in 0:\(String(format: "%02d", state.resendIn))")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        } else {
            Button("Resend code") { model.on(event: SignInEventResend.shared) }.disabled(state.busy)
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
            Text("Sign in as").font(.title2.weight(.semibold)).padding(.top, 16)
            Text(asked.email).fontWeight(.semibold)
            Text("You opened a sign-in link that was not asked for here. Continue only if this address is yours.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
            Problem(state: state)
        } footer: {
            MainButton(title: "Sign in", busy: state.busy) { model.on(event: SignInEventConfirmLink.shared) }
            Button("Cancel") { model.on(event: SignInEventBack.shared) }
                .disabled(state.busy)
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
