package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.ToggleButtonShapes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.LinkPreviews
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.RichText
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WaitingMark
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Reaction
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago

@Composable
internal fun FeedEntry(item: FeedItem, directory: Directory, joined: Boolean, actions: PageActions) {
    when (item) {
        is FeedItem.Created -> Event(
            SharedWords.pageSomeoneCreated(directory.person(item.by)?.name ?: SharedWords.noticeSomeone),
            item.at,
            joined
        )

        is FeedItem.Event -> Event(
            "${item.activity.actorName} ${describe(item.activity, LocalWallClock.current.today())}",
            item.activity.createdAt,
            joined
        )

        is FeedItem.Edited -> Event(
            "${item.version.authorName} ${edited(item.version)}",
            item.version.updatedAt,
            joined,
            onClick = { actions.open(Overlay.Version(item.version.id)) }
        )

        is FeedItem.Thread -> Thread(item, directory, actions)
    }
}

/** A recorded change, on the line that joins the changes. */
@Composable
private fun Event(words: String, at: Long, joined: Boolean, onClick: (() -> Unit)? = null) {
    val opens = if (onClick ==
        null
    ) {
        Modifier
    } else {
        Modifier.clickable(onClickLabel = SharedWords.pageShowChange, onClick = onClick)
    }
    Row(opens.fillMaxWidth().padding(horizontal = Space.screen).height(IntrinsicSize.Min)) {
        Column(Modifier.width(12.dp).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.padding(top = 6.dp).size(9.dp).border(1.5.dp, Tracklet.colors.textTertiary, CircleShape))
            if (joined) {
                Box(Modifier.padding(top = Space.xs).width(1.dp).weight(1f).background(Tracklet.colors.borderStrong))
            }
        }
        Column(Modifier.padding(start = Space.md, bottom = Space.lg)) {
            Text(
                words,
                style = Tracklet.type.secondary,
                // One that opens reads like the links on the page.
                color = if (onClick == null) Tracklet.colors.textSecondary else Tracklet.colors.textLink
            )
            Text(
                ago(at, LocalWallClock.current.now()),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textQuaternary
            )
        }
    }
}

@Composable
private fun Thread(thread: FeedItem.Thread, directory: Directory, actions: PageActions) {
    val shape = RoundedCornerShape(if (LocalLook.current == Look.Desktop) 8.dp else 14.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .padding(start = Space.screen, end = Space.screen, bottom = Space.lg)
            .background(Tracklet.colors.input, shape)
            .border(1.dp, Tracklet.colors.borderSubtle, shape)
            .padding(
                horizontal = Space.md,
                vertical = if (LocalLook.current == Look.Desktop) Space.sm else Space.md
            ),
        verticalArrangement = Arrangement.spacedBy(if (LocalLook.current == Look.Desktop) Space.sm else Space.md)
    ) {
        Said(thread.comment, directory, actions)
        thread.replies.forEach { reply ->
            Said(reply, directory, actions, Modifier.padding(start = Space.xxl))
        }
        if (!thread.comment.pending) {
            if (LocalLook.current == Look.Desktop) {
                DesktopButton({ actions.reply(thread.comment) }, label = SharedWords.pageReply, compact = true)
            } else {
                WordButton(SharedWords.pageReply, { actions.reply(thread.comment) }, quiet = true)
            }
        }
    }
}

@Composable
private fun Said(comment: Comment, directory: Directory, actions: PageActions, modifier: Modifier = Modifier) {
    val author = directory.person(comment.authorId)
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            author?.let { Avatar(it, size = 22.dp) }
            Text(
                author?.name ?: SharedWords.noticeSomeone,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.text
            )
            Text(
                ago(comment.createdAt, LocalWallClock.current.now()),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textQuaternary
            )
            if (comment.pending) WaitingMark()
            // A laptop adds a first reaction from the comment's head.
            val atHead = LocalLook.current == Look.Desktop && comment.reactions.isEmpty() && !comment.pending
            Spacer(Modifier.weight(1f))
            if (atHead) {
                DesktopButton(
                    { actions.open(Overlay.Reaction(comment.id)) },
                    glyph = TrackletIcons.Smile,
                    name = SharedWords.pageAddReaction,
                    compact = true
                )
            }
            // One's own is changed or deleted, another's reported: both from the same place.
            if (!comment.pending && LocalLook.current == Look.Desktop) {
                DesktopButton(
                    { actions.open(Overlay.CommentActions(comment.id)) },
                    glyph = TrackletIcons.More,
                    name = SharedWords.pageCommentActions,
                    compact = true
                )
            } else if (!comment.pending) {
                GlyphButton(
                    TrackletIcons.More,
                    SharedWords.pageCommentActions,
                    { actions.open(Overlay.CommentActions(comment.id)) },
                    tint = Tracklet.colors.textTertiary
                )
            }
        }
        RichText(comment.lines, style = Tracklet.type.secondary)
        LinkPreviews(comment.lines)
        if (!comment.pending && (comment.reactions.isNotEmpty() || LocalLook.current != Look.Desktop)) {
            Reactions(
                comment.reactions,
                onToggle = { actions.react(comment.id, it) },
                onAdd = { actions.open(Overlay.Reaction(comment.id)) }
            )
        }
    }
}

/** The reactions on something, and the button that adds one. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun Reactions(
    reactions: List<Reaction>,
    onToggle: (String) -> Unit,
    onAdd: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (LocalLook.current == Look.Desktop) return SmallReactions(reactions, onToggle, onAdd, modifier)
    FlowRow(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) {
        reactions.forEach { reaction ->
            val colors = Tracklet.colors
            // Pressed, and while it is yours, its corners change.
            ToggleButton(
                checked = reaction.mine,
                onCheckedChange = { onToggle(reaction.emoji) },
                modifier = Modifier
                    .heightIn(min = ReactionHeight)
                    .semantics { contentDescription = "${reaction.emoji} ${reaction.count}" },
                shapes = ToggleButtonShapes(CircleShape, RoundedCornerShape(Space.sm), RoundedCornerShape(Space.md)),
                colors = ToggleButtonDefaults.colors(
                    containerColor = colors.controlActive,
                    contentColor = colors.textSecondary,
                    checkedContainerColor = MaterialTheme.colorScheme.tertiaryContainer,
                    checkedContentColor = colors.text
                ),
                contentPadding = PaddingValues(horizontal = Space.md)
            ) {
                Text(reaction.emoji, style = Tracklet.type.secondary)
                Spacer(Modifier.width(Space.xs))
                Text("${reaction.count}", style = Tracklet.type.caption)
            }
        }
        FilledTonalIconButton(
            onClick = onAdd,
            shapes = IconButtonDefaults.shapes(),
            modifier = Modifier.size(ReactionHeight).semantics { contentDescription = SharedWords.pageAddReaction },
            colors = IconButtonDefaults.filledTonalIconButtonColors(
                containerColor = Tracklet.colors.controlActive,
                contentColor = Tracklet.colors.textTertiary
            )
        ) {
            Icon(TrackletIcons.Smile, null, modifier = Modifier.size(18.dp))
        }
    }
}

/** A laptop's: small chips, and a bare glyph that adds one. */
@Composable
private fun SmallReactions(
    reactions: List<Reaction>,
    onToggle: (String) -> Unit,
    onAdd: () -> Unit,
    modifier: Modifier
) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(Space.xs)) {
        reactions.forEach { reaction ->
            DesktopButton(
                { onToggle(reaction.emoji) },
                label = "${reaction.emoji} ${reaction.count}",
                chosen = reaction.mine,
                compact = true
            )
        }
        DesktopButton(onAdd, glyph = TrackletIcons.Smile, name = SharedWords.pageAddReaction, compact = true)
    }
}

private val ReactionHeight = 36.dp
