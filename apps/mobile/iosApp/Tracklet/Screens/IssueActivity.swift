/// An issue's activity: recorded changes, comments, reactions and the comment bar.

@preconcurrency import Shared
import SwiftUI

struct FeedEntry: View {
    let item: any FeedItem
    let directory: Directory
    /// Another entry follows on the line that joins the changes.
    let joined: Bool
    let model: IssuePageViewModel

    var body: some View {
        switch onEnum(of: item) {
        case .created(let created):
            Event(
                words: SharedWords.shared.pageSomeoneCreated(name: directory.person(id: created.by)?.name ?? SharedWords.shared.noticeSomeone),
                at: created.at,
                joined: joined
            )
        case .event(let event):
            Event(
                words: "\(event.activity.actorName) \(Times.shared.described(change: event.activity))",
                at: event.activity.createdAt,
                joined: joined
            )
        case .edited(let edited):
            Event(
                words: "\(edited.version.authorName) \(FeedKt.edited(version: edited.version))",
                at: edited.version.updatedAt,
                joined: joined
            ) {
                model.open(overlay: OverlayVersion(id: edited.version.id))
            }
        case .thread(let thread):
            Thread(thread: thread, directory: directory, model: model)
        }
    }
}

/// A recorded change, on the line that joins the changes.
private struct Event: View {
    let words: String
    let at: Int64
    let joined: Bool
    /// What tapping it opens, for a change that can be looked at.
    var action: (() -> Void)?

    var body: some View {
        if let action {
            Button(action: action) { line }
                .buttonStyle(.plain)
                .accessibilityHint(SharedWords.shared.pageShowsChange)
        } else {
            line
        }
    }

    private var line: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(spacing: 4) {
                Circle()
                    .stroke(Palette.textTertiary, lineWidth: 1.5)
                    .frame(width: 9, height: 9)
                    .padding(.top, 5)
                if joined { Rectangle().fill(Palette.borderStrong).frame(width: 1) }
            }
            .frame(width: 12)
            VStack(alignment: .leading, spacing: 2) {
                Text(words).font(.subheadline).foregroundStyle(action == nil ? Palette.text : Palette.textLink)
                Text(Times.shared.ago(at: at)).font(.caption).foregroundStyle(.secondary)
            }
            .padding(.bottom, 16)
            Spacer(minLength: 0)
        }
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .combine)
    }
}

private struct Thread: View {
    let thread: FeedItemThread
    let directory: Directory
    let model: IssuePageViewModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Said(comment: thread.comment, directory: directory, model: model)
            ForEach(thread.replies) { reply in
                Said(comment: reply, directory: directory, model: model).padding(.leading, 32)
            }
            if !thread.comment.pending {
                Button(SharedWords.shared.pageReply) { model.reply(to: thread.comment) }
                    .font(.subheadline)
                    .tint(.secondary)
                    .frame(minWidth: 44, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.input, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(Palette.borderSubtle))
        .padding(.bottom, 16)
    }
}

private struct Said: View {
    let comment: Comment
    let directory: Directory
    let model: IssuePageViewModel
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let author = directory.person(id: comment.authorId)
        // The date goes under the name at the largest sizes, which would otherwise break it.
        let signature = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2))
            : AnyLayout(HStackLayout(spacing: 8))
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                if let author { Avatar(person: author, size: 22) }
                signature {
                    Text(author?.name ?? SharedWords.shared.noticeSomeone).font(.subheadline.weight(.medium))
                    Text(Times.shared.ago(at: comment.createdAt)).font(.caption).foregroundStyle(.secondary)
                }
                if comment.pending { WaitingMark() }
                if !comment.pending {
                    Spacer()
                    Menu {
                        actions
                    } label: {
                        Image(systemName: "ellipsis")
                            .foregroundStyle(.secondary)
                            .frame(width: 44, height: 44)
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel(SharedWords.shared.pageCommentActions)
                }
            }
            VStack(alignment: .leading, spacing: 0) {
                RichText(lines: comment.lines, font: .subheadline)
                LinkPreviews(lines: comment.lines)
            }
            if !comment.pending {
                Reactions(reactions: comment.reactions) { model.react(commentId: comment.id, emoji: $0) } add: {
                    model.open(overlay: OverlayReaction(commentId: comment.id))
                }
            }
        }
    }

    /// One's own comment is edited or deleted; someone else's is reported, and its author blocked.
    @ViewBuilder
    private var actions: some View {
        if comment.authorId == directory.myId {
            Button(SharedWords.shared.pageEditComment, systemImage: "pencil") { model.rewriteComment(comment: comment) }
            Button(SharedWords.shared.pageDeleteComment, systemImage: "trash", role: .destructive) {
                model.open(overlay: OverlayDeleteComment(id: comment.id))
            }
        } else {
            Button(String(localized: "phone.report.comment"), systemImage: "flag") {
                model.askReport(commentId: comment.id, authorId: comment.authorId)
            }
            if let author = directory.blockable(authorId: comment.authorId) {
                let words = String(format: String(localized: "phone.block.person"), author.name)
                Button(words, systemImage: "person.slash", role: .destructive) { model.askBlock(userId: author.id) }
            }
        }
    }
}

/// The reactions on something, and the button that adds one.
struct Reactions: View {
    let reactions: [Reaction]
    let toggle: (String) -> Void
    let add: () -> Void

    var body: some View {
        Flow {
            ForEach(reactions, id: \.emoji) { reaction in
                Button {
                    toggle(reaction.emoji)
                } label: {
                    HStack(spacing: 4) {
                        Text(reaction.emoji).font(.subheadline)
                        Text("\(reaction.count)").font(.caption).foregroundStyle(.secondary)
                    }
                    .padding(.horizontal, 12)
                    .frame(minHeight: 32)
                    .background(
                        reaction.mine ? Palette.accent.opacity(0.16) : Palette.controlActive,
                        in: Capsule()
                    )
                    .overlay(Capsule().stroke(reaction.mine ? Palette.accent : Palette.borderSubtle))
                    .frame(minWidth: 44, minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("\(reaction.emoji) \(reaction.count)")
                .accessibilityAddTraits(reaction.mine ? .isSelected : [])
            }
            Button(action: add) {
                Image(systemName: "face.smiling")
                    .foregroundStyle(.secondary)
                    .frame(width: 32, height: 32)
                    .overlay(Circle().stroke(Palette.borderSubtle))
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(SharedWords.shared.pageAddReaction)
        }
    }
}

/// The comment bar: a floating field, with the send button once there is something to send.
struct CommentBar: View {
    let doing: Doing
    let directory: Directory
    let model: IssuePageViewModel
    @State private var words = ""
    @State private var chosen: TextSelection?
    @FocusState private var typing: Bool
    /// Nearly solid: the page scrolls behind the bar, and its words showed through the typed ones.
    private let ground = Color(.secondarySystemGroupedBackground).opacity(0.92)

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if doing.rewriting != nil {
                context(SharedWords.shared.pageEditingComment, stop: SharedWords.shared.pageStopEditing) { model.rewriteComment(comment: nil) }
            }
            if let answered = doing.replyTo {
                context(
                    SharedWords.shared.pageReplyingTo(name: directory.person(id: answered.authorId)?.name ?? SharedWords.shared.pageAComment),
                    stop: SharedWords.shared.pageStopReplying
                ) { model.reply(to: nil) }
            }
            MentionChoices(text: $words, chosen: $chosen, people: directory.members(keeping: [String]())) { model.mention(person: $0) }
            HStack(alignment: .bottom, spacing: 8) {
                TextField(
                    doing.replyTo == nil ? SharedWords.shared.pageComment : SharedWords.shared.pageReply,
                    text: $words,
                    selection: $chosen,
                    axis: .vertical
                )
                .lineLimit(1...6)
                .remeasuredWithTextSize()
                .focused($typing)
                .padding(.horizontal, 18)
                .padding(.vertical, 12)
                .glassPanel(cornerRadius: 24, tint: ground)
                if !words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Button {
                        model.writeComment(words: words)
                        model.send()
                        // Cleared here at once, not when the state says so.
                        words = ""
                        chosen = nil
                    } label: {
                        Image(systemName: "arrow.up")
                            .fontWeight(.semibold)
                            .frame(width: 46, height: 46)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .glassPanel(cornerRadius: 23, tint: ground)
                    .accessibilityLabel(SharedWords.shared.pageSendComment)
                }
            }
        }
        .typed($words, kept: doing.comment) { model.writeComment(words: $0) }
        .onChange(of: doing.replyTo?.id) { _, now in if now != nil { typing = true } }
        .onChange(of: doing.rewriting?.id) { _, now in if now != nil { typing = true } }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
    }

    private func context(_ words: String, stop: String, action: @escaping () -> Void) -> some View {
        HStack {
            Text(words).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
            Spacer()
            Button(action: action) {
                Image(systemName: "xmark").frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .tint(.secondary)
            .accessibilityLabel(stop)
        }
        .padding(.leading, 14)
        .padding(.trailing, 2)
        .glassPanel(cornerRadius: 18, tint: ground)
    }
}
