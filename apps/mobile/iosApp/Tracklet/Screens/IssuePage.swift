@preconcurrency import Shared
import SwiftUI

/// The page of the issue `name`, an id or an identifier.
struct IssuePageScreen: View {
    let name: String
    @State private var owner = ScreenOwner()
    @Environment(Router.self) private var router
    @Environment(\.pane) private var pane
    @Environment(\.wide) private var wide
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL

    var body: some View {
        // The iPad's outlive the screen (`Router.owner(ofIssue:)`).
        let model = (router.wide ? router.owner(ofIssue: name) : owner).models.issuePage(name: name)
        Observed(model.state) { state in
            content(state, model)
                .toolbar { toolbar(state, model) }
                .answeringKeys([.issue]) { answer($0, state, model) }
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
            VStack(alignment: .leading, spacing: 0) {
                // What the lists already keep of the issue heads the page while the rest is asked for.
                if let issue = state.opening, !issue.identifier.isEmpty {
                    VStack(alignment: .leading, spacing: 4) {
                        if !wide {
                            Text(issue.identifier).font(.footnote).foregroundStyle(.secondary)
                        }
                        Text(issue.title).font(.title2.weight(.bold)).accessibilityAddTraits(.isHeader)
                    }
                    .padding(.horizontal, 20)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                QuietScreen(
                    title: state.loading ? SharedWords.shared.pageLoading : SharedWords.shared.pageUnavailable,
                    detail: state.failure?.words
                ) {
                    if !state.loading { Button(SharedWords.shared.listRetry) { model.refresh() } }
                }
            }
        }
    }

    /// The registry's keys of an issue's page, for an issue the server has.
    private func answer(_ command: Shared.Command, _ state: IssuePageState, _ model: IssuePageViewModel) -> Bool {
        if command == .closeIssue {
            router.wide ? router.close(.issue(name)) : dismiss()
            return true
        }
        guard let page = state.page, !page.issue.identifier.isEmpty, !page.deleted else { return false }
        let property: IssueProperty? = switch command {
        case .pickStatus: .status
        case .pickAssignee: .assignee
        case .pickPriority: .priority
        case .pickLabel: .labels
        case .pickDue: .due
        case .pickEstimate: .estimate
        default: nil
        }
        if let property {
            model.open(overlay: OverlayProperty(property: property))
            return true
        }
        switch command {
        case .addRelation: model.open(overlay: OverlayRelationKinds.shared)
        case .addSubIssue: model.open(overlay: OverlaySubIssue(title: ""))
        case .duplicateIssue: model.duplicate()
        case .toggleSubscribe: model.toggleSubscription()
        case .deleteIssue: model.delete()
        case .copyIssueId:
            UIPasteboard.general.string = page.issue.identifier
            model.announce(words: SharedWords.shared.pageIdCopied(id: page.issue.identifier))
        case .copyLink:
            guard let address = model.webAddress() else { return false }
            UIPasteboard.general.string = address
            model.announce(words: SharedWords.shared.pageLinkCopied)
        case .copyGitBranch:
            guard let name = model.branchName() else { return false }
            UIPasteboard.general.string = name
            model.announce(words: SharedWords.shared.saidCopied)
        default: return false
        }
        return true
    }

    /// Everything for an issue the server has, little for one it has not. On the iPad, where the
    /// issue is said in the bar (`IssueCrumbs`), its link and its star stand beside the menu.
    @ToolbarContentBuilder
    private func toolbar(_ state: IssuePageState, _ model: IssuePageViewModel) -> some ToolbarContent {
        if wide {
            ToolbarItem(placement: .topBarLeading) {
                if let page = state.page { IssueCrumbs(issue: page.issue, directory: state.directory) }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                if let page = state.page, !page.issue.identifier.isEmpty, !page.deleted {
                    Button(SharedWords.shared.pageCopyLink, systemImage: "link") { copyLink(model) }
                    Button(
                        state.favorite ? SharedWords.shared.rowUnfavorite : SharedWords.shared.pageFavorite,
                        systemImage: state.favorite ? "star.fill" : "star"
                    ) { model.toggleFavorite() }
                }
                menu(state, model)
            }
        } else {
            ToolbarItemGroup(placement: .topBarTrailing) {
                ComposeButton()
                menu(state, model)
            }
        }
    }

    private func menu(_ state: IssuePageState, _ model: IssuePageViewModel) -> some View {
        Menu(SharedWords.shared.pageMoreOptions, systemImage: "ellipsis") {
            if let page = state.page, !page.issue.identifier.isEmpty, !page.deleted {
                Section {
                    Button(SharedWords.shared.pageEditDescription, systemImage: "square.and.pencil") {
                        model.open(overlay: OverlayDescribe.shared)
                    }
                    Button(SharedWords.shared.pageAttach, systemImage: "paperclip") { model.open(overlay: OverlayAttach.shared) }
                    Button(SharedWords.shared.rowAddSubIssue, systemImage: "arrow.turn.down.right") {
                        model.open(overlay: OverlaySubIssue(title: ""))
                    }
                    Button(SharedWords.shared.pageAddRelation, systemImage: "link.badge.plus") {
                        model.open(overlay: OverlayRelationKinds.shared)
                    }
                    Button(SharedWords.shared.rowRemind, systemImage: "bell") { model.open(overlay: OverlayRemind.shared) }
                }
                Section {
                    Button(
                        page.subscribed ? SharedWords.shared.rowUnsubscribe : SharedWords.shared.rowSubscribe,
                        systemImage: page.subscribed ? "bell.slash" : "bell.badge"
                    ) { model.toggleSubscription() }
                    Button(
                        state.favorite ? SharedWords.shared.rowUnfavorite : SharedWords.shared.pageFavorite,
                        systemImage: state.favorite ? "star.slash" : "star"
                    ) { model.toggleFavorite() }
                    Button(SharedWords.shared.pageCopyLink, systemImage: "link") { copyLink(model) }
                    Button(SharedWords.shared.rowCopyId, systemImage: "number") {
                        UIPasteboard.general.string = page.issue.identifier
                        model.announce(words: SharedWords.shared.pageIdCopied(id: page.issue.identifier))
                    }
                    Button(SharedWords.shared.rowCopyBranch, systemImage: "arrow.triangle.branch") {
                        guard let name = model.branchName() else { return }
                        UIPasteboard.general.string = name
                        model.announce(words: SharedWords.shared.saidCopied)
                    }
                }
                Section {
                    Button(SharedWords.shared.rowDuplicate, systemImage: "plus.square.on.square") { model.duplicate() }
                    Button(SharedWords.shared.rowArchive, systemImage: "archivebox") { model.archive() }
                    if state.directory?.mayDelete(creatorId: page.issue.creatorId) != false {
                        Button(SharedWords.shared.pageDelete, systemImage: "trash", role: .destructive) { model.delete() }
                    }
                }
            }
            moderation(state, model)
            Button(SharedWords.shared.pageRefresh, systemImage: "arrow.clockwise") { model.refresh() }
        }
    }

    /// Reporting an issue someone else wrote, and blocking them.
    @ViewBuilder
    private func moderation(_ state: IssuePageState, _ model: IssuePageViewModel) -> some View {
        if let page = state.page, !page.issue.identifier.isEmpty, !page.deleted,
           let directory = state.directory, directory.mayReport(authorId: page.issue.creatorId) {
            Section {
                Button(String(localized: "phone.report.issue"), systemImage: "flag") {
                    model.askReport(commentId: nil, authorId: page.issue.creatorId)
                }
                if let creator = directory.blockable(authorId: page.issue.creatorId) {
                    let words = String(format: String(localized: "phone.block.person"), creator.name)
                    Button(words, systemImage: "person.slash") { model.askBlock(userId: creator.id) }
                }
            }
        }
    }

    private func copyLink(_ model: IssuePageViewModel) {
        guard let address = model.webAddress() else { return }
        UIPasteboard.general.string = address
        model.announce(words: SharedWords.shared.pageLinkCopied)
    }
}

/// Where the issue is, in the iPad's bar: its team, its identifier and its title.
private struct IssueCrumbs: View {
    let issue: Issue
    let directory: Directory?

    var body: some View {
        let team = directory?.team(id: issue.teamId)
        HStack(spacing: 6) {
            if let team {
                Text(String(team.name.prefix(1)).uppercased())
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 18, height: 18)
                    .background(
                        team.color.map { Color(server: $0) } ?? Palette.accent,
                        in: RoundedRectangle(cornerRadius: 5)
                    )
                Text(team.name).foregroundStyle(.secondary)
                chevron
            }
            if !issue.identifier.isEmpty {
                Text(issue.identifier).font(.subheadline.monospaced()).foregroundStyle(.secondary)
                chevron
            }
            Text(shortened(issue.title, to: 44)).fontWeight(.medium).foregroundStyle(.primary)
        }
        .font(.subheadline)
        .lineLimit(1)
        .padding(.horizontal, 6)
        // A bar's item is offered no width of its own: it takes what it needs.
        .fixedSize()
        .accessibilityElement(children: .combine)
        .accessibilityLabel(issue.identifier.isEmpty ? issue.title : "\(issue.identifier), \(issue.title)")
    }

    private var chevron: some View {
        Image(systemName: "chevron.right")
            .font(.caption2.weight(.semibold))
            .foregroundStyle(.tertiary)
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
        // The desktop app's issue page: the content, at most its width, and the properties rail
        // once the pane is as wide as the content may be (the TRK-228 prototype).
        let rail = router.wide && width >= LayoutTokens.contentMax
        HStack(alignment: .top, spacing: 0) {
            content(rail: rail)
                .frame(maxWidth: rail ? LayoutTokens.contentMax : .infinity)
                .frame(maxWidth: .infinity)
            if rail {
                Divider().ignoresSafeArea(edges: .bottom)
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(SharedWords.shared.pageProperties)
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
        .environment(\.textFiles, page.attachments)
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
                Text(SharedWords.shared.pageActivity).font(.headline).accessibilityAddTraits(.isHeader)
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
            Text(SharedWords.shared.pageDeleted).font(.subheadline).foregroundStyle(Palette.danger)
            Spacer()
            Button(SharedWords.shared.pageRestore) { model.restore() }
        }
    }

    @ViewBuilder
    private var description: some View {
        if !page.description_.lines.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                RichText(lines: page.description_.lines)
                LinkPreviews(lines: page.description_.lines)
            }
            .padding(.vertical, 4)
        } else if !page.issue.identifier.isEmpty && !page.deleted {
            Button { model.open(overlay: OverlayDescribe.shared) } label: {
                Text(SharedWords.shared.pageAddDescription)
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
    @Environment(\.wide) private var wide

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            // The iPad has it in its bar (`IssueCrumbs`).
            if !wide || page.issue.identifier.isEmpty {
                Text(page.issue.identifier.isEmpty ? SharedWords.shared.pageNewNotSent : page.issue.identifier)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            TextField(SharedWords.shared.pageTitle, text: $title, axis: .vertical)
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
                        Text(SharedWords.shared.pageSubIssueOf).foregroundStyle(.secondary)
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
            Chip(name: SharedWords.shared.pageField(property: IssueProperty.status.title, value: status?.name ?? ""), label: status?.name ?? IssueProperty.status.title, action: pick(.status)) {
                StatusGlyph(kind: status?.kind ?? .backlog)
            }
            Chip(
                name: SharedWords.shared.propertyPriorityIs(priority: issue.priority.label()),
                label: issue.priority == .none ? nil : issue.priority.label(),
                action: pick(.priority)
            ) { PriorityGlyph(priority: issue.priority) }
            let assignee = directory.person(id: issue.assigneeId)
            Chip(
                name: SharedWords.shared.pageField(property: IssueProperty.assignee.title, value: assignee?.name ?? SharedWords.shared.pageNone),
                label: assignee?.name.split(separator: " ").first.map(String.init) ?? SharedWords.shared.pageAssign,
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
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.agent.title, value: agent.name), label: agent.name, action: pick(.agent)) {
                    Avatar(person: agent, size: 20)
                }
            }
            let labels = issue.labelIds.compactMap { directory.label(id: $0) }
            if let first = labels.first {
                Chip(
                    name: SharedWords.shared.pageField(property: IssueProperty.labels.title, value: labels.map(\.name).joined(separator: ", ")),
                    label: labels.count == 1 ? first.name : SharedWords.shared.pageLabelCount(count: Int32(labels.count)),
                    action: pick(.labels)
                ) { Dot(first.color) }
            }
            if let project = directory.project(id: issue.projectId) {
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.project.title, value: project.name), label: project.name, action: pick(.project)) {
                    ProjectMark(icon: project.icon, color: project.color, size: 18)
                }
            }
            if let milestone = milestones.first(where: { $0.id == issue.milestoneId }) {
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.milestone.title, value: milestone.name), label: milestone.name, action: pick(.milestone)) {
                    mark(.milestone)
                }
            }
            if let cycle = directory.cycle(id: issue.cycleId) {
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.cycle.title, value: cycle.title), label: cycle.title, action: pick(.cycle)) { mark(.cycle) }
            }
            if let points = issue.estimate {
                let words = EstimatesKt.estimateLabel(
                    value: points.int32Value,
                    scale: directory.team(id: issue.teamId)?.estimateScale ?? 0
                )
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.estimate.title, value: words), label: words, action: pick(.estimate)) { mark(.estimate) }
            }
            if let day = issue.dueOn {
                let words = Times.shared.day(day: day.int64Value)
                Chip(name: SharedWords.shared.pageField(property: IssueProperty.due.title, value: words), label: words, action: pick(.due)) { mark(.due) }
            }
            if !PageWordsKt.unset(issue: issue).isEmpty {
                Chip(name: SharedWords.shared.pageAddProperty, action: { open(OverlayAddProperty.shared) }) {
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
