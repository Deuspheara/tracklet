@preconcurrency import Shared
import SwiftUI

/// Issues by their identifier or their words; projects, views and teams by their names.
struct SearchScreen: View {
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var owner = ScreenOwner()
    @State private var words = ""
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide

    var body: some View {
        let model = owner.models.search()
        Observed(model.state) { state in
            List {
                Picker("Type", selection: Binding(get: { state.type }, set: { model.look(type: $0) })) {
                    ForEach(SearchType.allCases, id: \.self) { type in
                        Text(type.name.capitalized).tag(type)
                    }
                }
                .pickerStyle(.segmented)
                .listRowSeparator(.hidden)
                .listRowBackground(Color.clear)
                if let failure = state.failure {
                    Text("\(failure.words) Showing what is on this phone.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .listRowBackground(Color.clear)
                }
                Section {
                    ForEach(state.hits, id: \.self) { hit in
                        line(hit)
                    }
                } header: {
                    if !state.hits.isEmpty && state.words.trimmingCharacters(in: .whitespaces).isEmpty {
                        Text("Recently viewed").textCase(nil)
                    }
                }
            }
            .canvasList()
            .scrollDismissesKeyboard(.immediately)
            .overlay {
                if state.hits.isEmpty {
                    QuietScreen(title: emptyWords(state)).allowsHitTesting(false)
                }
            }
            .overlay(alignment: .top) {
                if state.searching { ProgressView().padding(.top, 56).accessibilityLabel("Searching") }
            }
        }
        .navigationTitle("Search")
        .searchable(
            text: $words,
            placement: .navigationBarDrawer(displayMode: .always),
            prompt: "Search workspace"
        )
        .autocorrectionDisabled()
        .onChange(of: words) { _, typed in model.type(words: typed) }
        .onAppear { words = model.state.value.words }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                if wide { WideComposeButton() } else { ComposeButton() }
            }
        }
        .wideTitle("Search", symbol: "magnifyingglass", wide: wide)
    }

    private func emptyWords(_ state: SearchState) -> String {
        if state.words.trimmingCharacters(in: .whitespaces).isEmpty {
            return "Find an issue by its title or identifier"
        }
        return state.searching ? "Searching…" : "No results"
    }

    private func line(_ hit: Hit) -> some View {
        Button {
            router.open(hit.target, from: pane)
        } label: {
            HStack(spacing: 12) {
                if let status = hit.status {
                    StatusGlyph(kind: status.kind, name: status.name)
                } else if hit.target.kind == .project {
                    ProjectMark(
                        icon: Companions.shared.icon(id: hit.target.id),
                        color: hit.color,
                        size: 22,
                        name: hit.target.kind.name
                    )
                } else {
                    Image(systemName: symbol(of: hit.target.kind))
                        .foregroundStyle(hit.color.isEmpty ? Color.secondary : Color(server: hit.color))
                        .accessibilityLabel(hit.target.kind.name)
                }
                Text(hit.target.name)
                    .foregroundStyle(.primary)
                    .lineLimit(textSize.isAccessibilitySize ? 3 : 1)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 32)
            .contentShape(Rectangle())
            .pointerRow()
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }
}
