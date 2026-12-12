@preconcurrency import Shared
import SwiftUI

extension View {
    /// What lies over the page when something is open: a sheet, the editor of the description, or
    /// the question whether to delete a comment.
    func issueOverlays(
        state: IssuePageState,
        page: IssueDetail,
        directory: Directory,
        model: IssuePageViewModel
    ) -> some View {
        modifier(IssueOverlays(state: state, page: page, directory: directory, model: model))
    }
}

private enum Cover {
    case sheet, editor, question, none
}

private struct IssueOverlays: ViewModifier {
    let state: IssuePageState
    let page: IssueDetail
    let directory: Directory
    let model: IssuePageViewModel

    func body(content: Content) -> some View {
        content
            .sheet(isPresented: shown(.sheet)) {
                OverlaySheet(state: state, page: page, directory: directory, model: model)
                    .tint(Palette.accent)
            }
            .fullScreenCover(isPresented: shown(.editor)) {
                DescriptionEditor(name: page.issue.id) { model.close() }
                    .tint(Palette.accent)
            }
            .confirmationDialog(SharedWords.shared.pageDeleteCommentAsk, isPresented: shown(.question), titleVisibility: .visible) {
                if let overlay = state.doing.overlay, case .deleteComment(let asked) = onEnum(of: overlay) {
                    Button(SharedWords.shared.pageDeleteForGood, role: .destructive) { model.deleteComment(commentId: asked.id) }
                }
                Button(SharedWords.shared.pageKeepIt, role: .cancel) {}
            }
    }

    private var cover: Cover {
        guard let overlay = state.doing.overlay else { return .none }
        switch onEnum(of: overlay) {
        case .describe: return .editor
        case .deleteComment: return .question
        default: return .sheet
        }
    }

    private func shown(_ kind: Cover) -> Binding<Bool> {
        Binding(
            get: { cover == kind },
            // Closing one that another has already taken the place of closes nothing.
            set: { open in
                if !open, let overlay = model.state.value.doing.overlay, kindOf(overlay) == kind { model.close() }
            }
        )
    }

    private func kindOf(_ overlay: any Overlay) -> Cover {
        switch onEnum(of: overlay) {
        case .describe: .editor
        case .deleteComment: .question
        default: .sheet
        }
    }
}

private struct OverlaySheet: View {
    let state: IssuePageState
    let page: IssueDetail
    let directory: Directory
    let model: IssuePageViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane

    var body: some View {
        if let overlay = state.doing.overlay {
            switch onEnum(of: overlay) {
            case .property(let asked):
                PropertySheet(
                    property: asked.property,
                    issue: page.issue,
                    directory: directory,
                    milestones: state.looked.milestones.filter { $0.projectId == page.issue.projectId },
                    onEdit: { model.edit(edit: $0) },
                    onClose: { model.close() }
                )
                .id(asked.property)
            case .addProperty:
                frame(SharedWords.shared.pageAddProperty) {
                    List(PageWordsKt.unset(issue: page.issue), id: \.self) { property in
                        ChoiceRow(title: property.title, selected: false) {
                            model.open(overlay: OverlayProperty(property: property))
                        } leading: {
                            Image(systemName: symbol(of: property))
                        }
                    }
                }
            case .reaction(let asked):
                frame(SharedWords.shared.pageReaction) {
                    List(PageWordsKt.offeredEmoji, id: \.sign) { emoji in
                        ChoiceRow(title: emoji.name, selected: false) {
                            model.react(commentId: asked.commentId, emoji: emoji.sign)
                        } leading: {
                            Text(emoji.sign)
                        }
                    }
                }
            case .subIssue(let asked):
                SubIssueSheet(title: asked.title, model: model)
            case .relationKinds:
                frame(SharedWords.shared.pageAddRelation) {
                    List(PageWordsKt.offeredRelations, id: \.self) { kind in
                        Button(kind.title()) {
                            model.open(overlay: OverlayRelated(kind: kind, words: ""))
                        }
                        .tint(.primary)
                    }
                }
            case .related(let asked):
                RelatedSheet(kind: asked.kind, words: asked.words, state: state, directory: directory, model: model)
            case .relation(let asked):
                if let relation = page.relations.first(where: { $0.id == asked.id }) {
                    frame(relation.issue.identifier) {
                        List {
                            Button(SharedWords.shared.rowOpen) {
                                model.close()
                                router.open(.issue(relation.issue.id), from: pane)
                            }
                            Button(SharedWords.shared.pageRemoveRelation, role: .destructive) { model.unrelate(relationId: relation.id) }
                        }
                    }
                }
            case .attach:
                AttachSheet(
                    onFile: { name, bytes in model.attach(filename: name, bytes: bytes) },
                    onClose: { model.close() }
                )
            case .commentActions(let asked):
                if let comment = page.comments.first(where: { $0.id == asked.id }) {
                    frame(SharedWords.shared.pageYourComment) {
                        List {
                            Button(SharedWords.shared.pageEditComment) { model.rewriteComment(comment: comment) }
                            Button(SharedWords.shared.pageDeleteComment, role: .destructive) {
                                model.open(overlay: OverlayDeleteComment(id: comment.id))
                            }
                        }
                    }
                }
            case .remind:
                frame(SharedWords.shared.rowRemind) {
                    List {
                        ForEach(Times.shared.reminders(), id: \.name) { choice in
                            ChoiceRow(
                                title: choice.name,
                                selected: false,
                                detail: Times.shared.moment(at: choice.at)
                            ) {
                                model.remind(at: choice.at, said: choice.name)
                            } leading: {
                                Image(systemName: "bell")
                            }
                        }
                        if let reminder = state.looked.reminder {
                            ChoiceRow(
                                title: SharedWords.shared.pageRemoveReminder,
                                selected: false,
                                detail: Times.shared.moment(at: reminder.at)
                            ) {
                                model.forgetReminder()
                            } leading: {
                                Image(systemName: "bell.slash")
                            }
                        }
                    }
                }
            case .version:
                VersionSheet(look: state.looked.version, onRetry: { model.open(overlay: OverlayVersion(id: $0)) }) {
                    model.close()
                }
            case .report(let asked):
                frame(ReportSheet.title(of: asked)) {
                    ReportSheet(report: asked, directory: directory, model: model)
                }
            case .block(let asked):
                let name = directory.person(id: asked.userId)?.name ?? SharedWords.shared.noticeSomeone
                frame(String(format: String(localized: "phone.block.title"), name)) {
                    BlockSheet(asked: asked, model: model)
                }
            case .describe, .deleteComment:
                EmptyView()
            }
        }
    }

    private func frame(_ title: String, @ViewBuilder content: () -> some View) -> some View {
        SheetFrame(title: title, onClose: { model.close() }, content: content)
    }
}

private struct SubIssueSheet: View {
    let title: String
    let model: IssuePageViewModel
    @State private var words = ""
    @FocusState private var typing: Bool

    var body: some View {
        SheetFrame(title: SharedWords.shared.pageNewSubIssue, onClose: { model.close() }, detents: [.medium, .large]) {
            Form {
                TextField(SharedWords.shared.pageTitleField, text: $words)
                    .focused($typing)
                    .submitLabel(.done)
                    .onSubmit(create)
                Button(SharedWords.shared.pageCreateSubIssue, action: create)
                    .disabled(words.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        // Words typed are not lost to a swipe.
        .interactiveDismissDisabled(words != title)
        .onAppear {
            words = title
            typing = true
        }
    }

    private func create() {
        // What the field holds is what is filed.
        model.open(overlay: OverlaySubIssue(title: words))
        model.addSubIssue()
    }
}

private struct RelatedSheet: View {
    let kind: RelationKind
    let words: String
    let state: IssuePageState
    let directory: Directory
    let model: IssuePageViewModel
    @State private var typed = ""

    var body: some View {
        SheetFrame(title: kind.title(), onClose: { model.close() }, detents: [.large]) {
            List(state.looked.candidates) { issue in
                let status = directory.state(id: issue.stateId)
                ChoiceRow(title: "\(issue.identifier): \(issue.title)", selected: false) {
                    model.relate(other: issue)
                } leading: {
                    StatusGlyph(kind: status?.kind ?? .backlog, name: status?.name ?? "")
                }
            }
            .searchable(text: $typed, placement: .navigationBarDrawer(displayMode: .always), prompt: SharedWords.shared.pageSearchIssues)
            .onChange(of: typed) { _, now in model.open(overlay: OverlayRelated(kind: kind, words: now)) }
        }
        .onAppear { typed = words }
    }
}
