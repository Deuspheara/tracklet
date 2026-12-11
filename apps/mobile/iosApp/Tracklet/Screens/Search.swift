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
                Picker(String(localized: "phone.search.type"), selection: Binding(get: { state.type }, set: { model.look(type: $0) })) {
                    ForEach(SearchType.allCases, id: \.self) { type in
                        Text(type.label()).tag(type)
                    }
                }
                .pickerStyle(.segmented)
                .listRowSeparator(.hidden)
                .listRowBackground(Color.clear)
                if let failure = state.failure {
                    Text(String(format: String(localized: "phone.search.offline"), failure.words))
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
                        Text(String(localized: "phone.search.recent")).textCase(nil)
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
                if state.searching { ProgressView().padding(.top, 56).accessibilityLabel(String(localized: "phone.search.searchingLabel")) }
            }
        }
        .navigationTitle(String(localized: "phone.search.title"))
        .searchable(
            text: $words,
            placement: .navigationBarDrawer(displayMode: .always),
            prompt: Text(String(localized: "phone.search.field"))
        )
        .autocorrectionDisabled()
        .onChange(of: words) { _, typed in model.type(words: typed) }
        .onAppear { words = model.state.value.words }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                if wide { WideComposeButton() } else { ComposeButton() }
            }
        }
        .wideTitle(String(localized: "phone.search.title"), symbol: "magnifyingglass", wide: wide)
    }

    private func emptyWords(_ state: SearchState) -> String {
        if state.words.trimmingCharacters(in: .whitespaces).isEmpty {
            return String(localized: "phone.search.hint")
        }
        return state.searching
            ? String(localized: "phone.search.searching") : String(localized: "phone.search.none")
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
                        name: hit.target.kind.label()
                    )
                } else {
                    Image(systemName: symbol(of: hit.target.kind))
                        .foregroundStyle(hit.color.isEmpty ? Color.secondary : Color(server: hit.color))
                        .accessibilityLabel(hit.target.kind.label())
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
