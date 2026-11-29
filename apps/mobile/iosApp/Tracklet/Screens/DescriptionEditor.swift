@preconcurrency import Shared
import SwiftUI

/// The editor of an issue's description, over its page.
struct DescriptionEditor: View {
    let name: String
    let onClose: () -> Void
    @State private var owner = ScreenOwner()

    var body: some View {
        let model = owner.models.description(name: name)
        NavigationStack {
            Observed(model.state) { state in
                Editor(state: state, model: model)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Close") { model.close() }.tint(.primary)
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button(state.saving ? "Saving…" : "Save") { model.save() }
                                // A conflict is settled by its own choices.
                                .disabled(state.text == nil || state.saving || state.theirs != nil)
                        }
                    }
                    .onChange(of: state.done) { _, done in if done { onClose() } }
            }
            .navigationTitle("Description")
            .navigationBarTitleDisplayMode(.inline)
            .background(Palette.canvas)
        }
        .task { model.open() }
    }
}

private struct Editor: View {
    let state: DescriptionState
    let model: DescriptionViewModel
    @State private var words = ""
    @State private var chosen: TextSelection?
    @State private var seeing = false
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let theirs = state.theirs { conflict(theirs) }
            if state.restored && state.theirs == nil {
                banner("What you had written is still here.") {
                    Button("Discard", role: .destructive) { model.discard() }
                }
            }
            if let failure = state.failure {
                Text("Not saved. \(failure.words) Your text is kept.")
                    .font(.subheadline)
                    .foregroundStyle(Palette.danger)
                    .padding(.horizontal, 20)
            }
            if let text = state.text {
                TextEditor(text: $words, selection: $chosen)
                    .scrollContentBackground(.hidden)
                    .focused($typing)
                    .padding(.horizontal, 16)
                    .overlay(alignment: .topLeading) {
                        if words.isEmpty {
                            Text("Add description…")
                                .foregroundStyle(.tertiary)
                                .padding(.horizontal, 21)
                                .padding(.top, 8)
                                .allowsHitTesting(false)
                        }
                    }
                    .typed($words, kept: text) { model.type(text: $0) }
                    .onAppear { typing = true }
                    .accessibilityLabel("Description")
            } else {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .safeAreaInset(edge: .bottom) {
            if state.text != nil {
                VStack(spacing: 8) {
                    MentionChoices(text: $words, chosen: $chosen, people: state.people) {
                        model.mention(person: $0)
                    }
                    HStack(spacing: 22) {
                        FormatBar(text: $words, chosen: $chosen)
                    }
                    .labelStyle(.iconOnly)
                    .tint(.primary)
                    .padding(.horizontal, 18)
                    .frame(minHeight: 46)
                    .glassPanel(cornerRadius: 23)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
        }
    }

    /// Someone else saved meanwhile: what is written is kept, and the writer chooses.
    private func conflict(_ theirs: Description) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            banner("Someone else changed this description while you were writing.") {
                Button("Keep mine") { model.replaceTheirs() }
                Button("Take theirs") { model.takeTheirs() }
                Button(seeing ? "Hide theirs" : "See theirs") { seeing.toggle() }.tint(.secondary)
            }
            if seeing {
                ScrollView { RichText(lines: theirs.lines, font: .subheadline).padding(.horizontal, 20) }
                    .frame(maxHeight: 220)
            }
        }
    }

    private func banner(_ words: String, @ViewBuilder actions: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(words).font(.subheadline)
            HStack(spacing: 16) { actions() }.buttonStyle(.borderless)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14)
        .background(Palette.controlActive, in: RoundedRectangle(cornerRadius: 16))
        .padding(.horizontal, 12)
    }
}
