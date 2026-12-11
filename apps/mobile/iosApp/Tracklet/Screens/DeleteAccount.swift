@preconcurrency import Shared
import SwiftUI

/// Deleting the account: what goes and what stays, what must be done first, then a mailed code.
/// The words are the shared `DeletionWords`, the same as Android's.
struct DeleteAccountPage: View {
    let state: SettingsState
    let model: SettingsViewModel
    @State private var code = ""
    @FocusState private var typing: Bool

    private var words: DeletionWords { DeletionWords.shared }
    private var said: SharedWords { SharedWords.shared }

    var body: some View {
        let deletion = state.deletion
        Form {
            if let preview = deletion.preview {
                Section {
                    Text(said.deleteIntro).fontWeight(.semibold)
                }
                Section(said.deleteGoes) {
                    ForEach(words.goes(preview: preview), id: \.self) { Text($0) }
                }
                Section(said.deleteStays) {
                    Text(words.stays(preview: preview)).foregroundStyle(.secondary)
                }
                handovers(preview)
                lone(preview, deletion)
                if !deletion.blocked { confirm(deletion) }
            } else if let failure = state.failure {
                Text(failure.words).foregroundStyle(Palette.danger)
                Button(String(localized: "phone.settings.tryAgain")) { model.loadDeletion() }
            } else {
                Text(String(localized: "phone.settings.loading")).foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func handovers(_ preview: DeletionPreview) -> some View {
        if !preview.handovers.isEmpty {
            Section(said.deleteHandover) {
                ForEach(preview.handovers, id: \.id) { workspace in
                    Text(words.handover(workspace: workspace))
                    if let url = URL(string: words.membersAddress(server: state.signed.server, workspace: workspace)) {
                        Link(said.deleteMembers, destination: url)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func lone(_ preview: DeletionPreview, _ deletion: Deletion) -> some View {
        if !preview.lone.isEmpty {
            if preview.loneUnsupported {
                Section {
                    ForEach(preview.lone, id: \.id) { Text($0.name).fontWeight(.semibold) }
                    if let url = URL(string: state.signed.supportAddress) {
                        Link(said.deleteSupport, destination: url)
                    }
                } header: {
                    Text(said.deleteLone)
                } footer: {
                    Text(said.deleteUnsupported).foregroundStyle(Palette.danger)
                }
            } else {
                Section {
                    ForEach(preview.lone, id: \.id) { workspace in
                        Toggle(words.lone(workspace: workspace), isOn: Binding(
                            get: { deletion.ticked.contains(workspace.id) },
                            set: { _ in model.tick(workspace: workspace.id) }
                        ))
                        .toggleStyle(.switch)
                    }
                } header: {
                    Text(said.deleteLone)
                } footer: {
                    Text(said.deleteLoneNote)
                }
            }
        }
    }

    @ViewBuilder
    private func confirm(_ deletion: Deletion) -> some View {
        Section {
            if let refusal = deletion.refusal {
                Text(words.refusal(reason: refusal)).foregroundStyle(Palette.danger)
            }
            if let failure = state.failure {
                Text(failure.words).foregroundStyle(Palette.danger)
            }
            if deletion.codeSent {
                Text(words.code(email: state.signed.email)).foregroundStyle(.secondary)
                TextField(said.deleteCodeLabel, text: $code)
                    .typed($code, kept: deletion.code) { model.deletionCode(typed: $0) }
                    .textContentType(.oneTimeCode)
                    .keyboardType(.numberPad)
                    .focused($typing)
                    .disabled(deletion.busy)
                    .onAppear { typing = true }
                Button(role: .destructive) {
                    model.deleteAccount()
                } label: {
                    HStack {
                        Text(said.deleteDelete)
                        if deletion.busy { Spacer(); ProgressView() }
                    }
                }
                .disabled(!deletion.canDelete)
                Button(said.deleteSendAgain) { model.sendDeletionCode() }
                    .disabled(deletion.busy)
            } else {
                Button {
                    model.sendDeletionCode()
                } label: {
                    HStack {
                        Text(said.deleteSendCode)
                        if deletion.busy { Spacer(); ProgressView() }
                    }
                }
                .disabled(!deletion.canSendCode)
            }
        } header: {
            Text(said.deleteConfirm)
        }
    }
}
