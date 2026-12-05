@preconcurrency import Shared
import SwiftUI

/// The page of the issue `name`, an id or an identifier.
struct IssuePageScreen: View {
    let name: String
    @State private var owner = ScreenOwner()
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL

    var body: some View {
        let model = owner.models.issuePage(name: name)
        Observed(model.state) { state in
            content(state, model)
                .toolbar { toolbar(state, model) }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarVisibility(router.wide ? .automatic : .hidden, for: .tabBar)
        .background(Palette.canvas)
        .askingAgain { model.shown() }
        .task {
            for await event in model.leads {
                switch onEnum(of: event) {
                // On the iPad the issue may be the detail beside a list, which has no way back.
                case .leave: router.wide ? router.close(.issue(name)) : dismiss()
                case .open(let to): router.open(.issue(to.issueId), from: pane)
                case .browse(let file):
                    if let url = URL(string: file.address) { openURL(url) }
                }
            }
        }
    }

    @ViewBuilder
    private func content(_ state: IssuePageState, _ model: IssuePageViewModel) -> some View {
        if let page = state.page, let directory = state.directory {
            IssueBody(state: state, page: page, directory: directory, model: model)
                .safeAreaInset(edge: .bottom) {
                    if !page.issue.identifier.isEmpty && !page.deleted {
                        CommentBar(doing: state.doing, directory: directory, model: model)
                    }
                }
                .issueOverlays(state: state, page: page, directory: directory, model: model)
        } else {
            QuietScreen(
                title: state.loading ? "Loading…" : "This issue is not available",
                detail: state.failure?.words
            ) {
                if !state.loading { Button("Try again") { model.refresh() } }
            }
        }
    }

    /// Everything for an issue the server has, little for one it has not.
    @ToolbarContentBuilder
    private func toolbar(_ state: IssuePageState, _ model: IssuePageViewModel) -> some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            ComposeButton()
            Menu("More options", systemImage: "ellipsis") {
                if let page = state.page, !page.issue.identifier.isEmpty, !page.deleted {
                    Section {
                        Button("Edit description", systemImage: "square.and.pencil") {
                            model.open(overlay: OverlayDescribe.shared)
                        }
                        Button("Attach file", systemImage: "paperclip") { model.open(overlay: OverlayAttach.shared) }
                        Button("Add sub-issue", systemImage: "arrow.turn.down.right") {
                            model.open(overlay: OverlaySubIssue(title: ""))
                        }
                        Button("Add relation", systemImage: "link.badge.plus") {
                            model.open(overlay: OverlayRelationKinds.shared)
                        }
                        Button("Remind me", systemImage: "bell") { model.open(overlay: OverlayRemind.shared) }
                    }
                    Section {
                        Button(
                            state.favorite ? "Remove from favorites" : "Favorite",
                            systemImage: state.favorite ? "star.slash" : "star"
                        ) { model.toggleFavorite() }
                        Button("Copy link", systemImage: "link") {
                            guard let address = model.webAddress() else { return }
                            UIPasteboard.general.string = address
                            model.announce(words: "Link copied")
                        }
                        Button("Copy ID", systemImage: "number") {
                            UIPasteboard.general.string = page.issue.identifier
                            model.announce(words: "\(page.issue.identifier) copied")
                        }
                    }
                    Section {
                        Button("Duplicate", systemImage: "plus.square.on.square") { model.duplicate() }
                        Button("Archive", systemImage: "archivebox") { model.archive() }
                        Button("Delete", systemImage: "trash", role: .destructive) { model.delete() }
                    }
                }
                Button("Refresh", systemImage: "arrow.clockwise") { model.refresh() }
            }
        }
    }
}

private struct IssueBody: View {
    let state: IssuePageState
    let page: IssueDetail
    let directory: Directory
    let model: IssuePageViewModel
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane

    /// The width the page has: on a wide iPad pane the properties stand in a rail beside it.
    @State private var width: CGFloat = 0

    var body: some View {
        // The desktop app's issue page: the content, at most its width, and the properties rail.
        let rail = router.wide && width >= LayoutTokens.expanded
        HStack(alignment: .top, spacing: 0) {
            content(rail: rail)
                .frame(maxWidth: rail ? LayoutTokens.contentMax : .infinity)
                .frame(maxWidth: .infinity)
            if rail {
                Divider().ignoresSafeArea(edges: .bottom)
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Properties")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .accessibilityAddTraits(.isHeader)
                        properties(vertical: true)
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(width: LayoutTokens.railWidth)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }

    private func properties(vertical: Bool) -> some View {
        IssueProperties(
            issue: page.issue,
            directory: directory,
            milestones: state.looked.milestones,
            vertical: vertical,
            open: { model.open(overlay: $0) }
        )
    }

    private func content(rail: Bool) -> some View {
        let feed = FeedKt.feedOf(page: page)
        return ScrollView {
            LazyVStack(alignment: .leading, spacing: 12) {
                if page.deleted { deleted }
                IssueHead(page: page, doing: state.doing, model: model)
                if !rail { properties(vertical: false) }
                description
                Reactions(reactions: page.reactions) { model.react(commentId: nil, emoji: $0) } add: {
                    model.open(overlay: OverlayReaction(commentId: nil))
                }
                if !page.children.isEmpty { SubIssues(page: page, directory: directory, model: model) }
                if !page.relations.isEmpty { Relations(page: page, directory: directory, model: model) }
                if !page.attachments.isEmpty || !page.codeLinks.isEmpty { Files(page: page, model: model) }
                if !page.branches.isEmpty { Branches(page: page, directory: directory) }
                Divider().padding(.top, 8)
                Text("Activity").font(.headline).accessibilityAddTraits(.isHeader)
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(feed.indices, id: \.self) { index in
                        FeedEntry(
                            item: feed[index],
                            directory: directory,
                            joined: index < feed.count - 1,
                            model: model
                        )
                    }
                }
                if let failure = state.failure { FailureRow(failure: failure) }
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 20)
        }
        .scrollDismissesKeyboard(.interactively)
        .refreshable { await pulled(model.state, busy: \.refreshing) { model.refresh() } }
    }

    private var deleted: some View {
        HStack {
            Text("This issue was deleted").font(.subheadline).foregroundStyle(Palette.danger)
            Spacer()
            Button("Restore") { model.restore() }
        }
    }

    @ViewBuilder
    private var description: some View {
        if !page.description_.lines.isEmpty {
            RichText(lines: page.description_.lines).padding(.vertical, 4)
        } else if !page.issue.identifier.isEmpty && !page.deleted {
            Button { model.open(overlay: OverlayDescribe.shared) } label: {
                Text("Add description…")
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            }
            .tint(.secondary)
        }
    }
}

/// The identifier, the title, which is changed by touching it, and the issue this one is part of.
private struct IssueHead: View {
    let page: IssueDetail
    let doing: Doing
    let model: IssuePageViewModel
    @State private var title = ""
    @FocusState private var editing: Bool
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(page.issue.identifier.isEmpty ? "New issue · not sent" : page.issue.identifier)
                .font(.footnote)
                .foregroundStyle(.secondary)
            TextField("Issue title", text: $title, axis: .vertical)
                .font(.title2.weight(.bold))
                .remeasuredWithTextSize()
                .focused($editing)
                .submitLabel(.done)
                .accessibilityAddTraits(.isHeader)
                .onChange(of: title) { _, now in
                    guard editing else { return }
                    // Return ends the title rather than breaking it.
                    if now.contains("\n") {
                        title = now.replacingOccurrences(of: "\n", with: "")
                        editing = false
                    } else {
                        model.editTitle(title: now)
                    }
                }
                .onChange(of: editing) { _, now in
                    if now {
                        model.editTitle(title: title)
                    } else {
                        model.saveTitle()
                    }
                }
                .onChange(of: page.issue.title, initial: true) { _, now in
                    if !editing { title = now }
                }
            if let parent = page.parent {
                Button {
                    router.open(.issue(parent.id), from: pane)
                } label: {
                    HStack(spacing: 8) {
                        Text("Sub-issue of").foregroundStyle(.secondary)
                        Text("\(parent.identifier): \(parent.title)").foregroundStyle(.primary).lineLimit(1)
                    }
                    .font(.subheadline)
                    .frame(minHeight: 44)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

/// The properties that are set, as chips, and a button for the others.
struct IssueProperties: View {
    let issue: Issue
    let directory: Directory
    var milestones: [Milestone] = []
    /// One under the other, in the iPad's properties rail.
    var vertical = false
    let open: (any Overlay) -> Void

    var body: some View {
        let layout = vertical
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8))
            : AnyLayout(Flow())
        layout {
            let status = directory.state(id: issue.stateId)
            Chip(name: "Status: \(status?.name ?? "")", label: status?.name ?? "Status", action: pick(.status)) {
                StatusGlyph(kind: status?.kind ?? .backlog)
            }
            Chip(
                name: "Priority: \(issue.priority.label())",
                label: issue.priority == .none ? nil : issue.priority.name,
                action: pick(.priority)
            ) { PriorityGlyph(priority: issue.priority) }
            let assignee = directory.person(id: issue.assigneeId)
            Chip(
                name: "Assignee: \(assignee?.name ?? "none")",
                label: assignee?.name.split(separator: " ").first.map(String.init) ?? "Assign",
                quiet: assignee == nil,
                action: pick(.assignee)
            ) {
                if let assignee {
                    Avatar(person: assignee, size: 20)
                } else {
                    mark(.assignee)
                }
            }
            if let agent = directory.person(id: issue.delegateId) {
                Chip(name: "Agent: \(agent.name)", label: agent.name, action: pick(.agent)) {
                    Avatar(person: agent, size: 20)
                }
            }
            let labels = issue.labelIds.compactMap { directory.label(id: $0) }
            if let first = labels.first {
                Chip(
                    name: "Labels: \(labels.map(\.name).joined(separator: ", "))",
                    label: labels.count == 1 ? first.name : "\(labels.count) labels",
                    action: pick(.labels)
                ) { Dot(first.color) }
            }
            if let project = directory.project(id: issue.projectId) {
                Chip(name: "Project: \(project.name)", label: project.name, action: pick(.project)) {
                    mark(.project, color: project.color)
                }
            }
            if let milestone = milestones.first(where: { $0.id == issue.milestoneId }) {
                Chip(name: "Milestone: \(milestone.name)", label: milestone.name, action: pick(.milestone)) {
                    mark(.milestone)
                }
            }
            if let cycle = directory.cycle(id: issue.cycleId) {
                Chip(name: "Cycle: \(cycle.title)", label: cycle.title, action: pick(.cycle)) { mark(.cycle) }
            }
            if let points = issue.estimate {
                let words = EstimatesKt.estimateLabel(
                    value: points.int32Value,
                    scale: directory.team(id: issue.teamId)?.estimateScale ?? 0
                )
                Chip(name: "Estimate: \(words)", label: words, action: pick(.estimate)) { mark(.estimate) }
            }
            if let day = issue.dueOn {
                let words = Times.shared.day(day: day.int64Value)
                Chip(name: "Due date: \(words)", label: words, action: pick(.due)) { mark(.due) }
            }
            if !PageWordsKt.unset(issue: issue).isEmpty {
                Chip(name: "Add property", action: { open(OverlayAddProperty.shared) }) {
                    Image(systemName: "plus").foregroundStyle(.secondary)
                }
            }
        }
    }

    private func pick(_ property: IssueProperty) -> () -> Void {
        { open(OverlayProperty(property: property)) }
    }

    private func mark(_ property: IssueProperty, color: String? = nil) -> some View {
        Image(systemName: symbol(of: property))
            .font(.footnote)
            .foregroundStyle(color.map { Color(server: $0) } ?? Color.secondary)
    }
}
