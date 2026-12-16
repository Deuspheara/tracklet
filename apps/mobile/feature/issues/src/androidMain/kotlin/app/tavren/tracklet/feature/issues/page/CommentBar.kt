package app.tavren.tracklet.feature.issues.page

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MarkupEditor
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.floating
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.presentation.SharedWords

/** The comment bar: a floating field, with the send button once there is something to send. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun CommentBar(doing: Doing, directory: Directory, actions: PageActions) {
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.sm)) {
        if (doing.rewriting != null) {
            Row(
                Modifier.fillMaxWidth().padding(start = Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    SharedWords.pageEditingComment,
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary,
                    modifier = Modifier.weight(1f)
                )
                GlyphButton(TrackletIcons.Close, SharedWords.pageStopEditing, { actions.rewriteComment(null) })
            }
        }
        doing.replyTo?.let { answered ->
            Row(
                Modifier.fillMaxWidth().padding(start = Space.md),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    SharedWords.pageReplyingTo(directory.person(answered.authorId)?.name ?: SharedWords.pageAComment),
                    style = Tracklet.type.caption,
                    color = Tracklet.colors.textTertiary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                GlyphButton(TrackletIcons.Close, SharedWords.pageStopReplying, { actions.reply(null) })
            }
        }
        if (LocalLook.current == Look.Desktop) {
            BoxedComment(doing, directory, actions)
            return@Column
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.Bottom
        ) {
            MarkupEditor(
                doing.comment,
                actions::writeComment,
                if (doing.replyTo == null) SharedWords.pageComment else SharedWords.pageReply,
                directory.members(),
                actions::mention,
                modifier = Modifier.weight(1f),
                fieldModifier = Modifier
                    .background(Tracklet.colors.controlActive, RoundedCornerShape(28.dp))
                    .heightIn(min = 56.dp, max = 160.dp)
                    .padding(horizontal = Space.xl, vertical = Space.md),
                formatting = false,
                choicesAbove = true,
                centered = true
            )
            AnimatedVisibility(
                visible = doing.comment.isNotBlank(),
                enter = scaleIn(spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium)) + expandHorizontally(),
                exit = scaleOut() + shrinkHorizontally()
            ) {
                FilledIconButton(
                    onClick = actions::send,
                    shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier.size(56.dp).semantics { contentDescription = SharedWords.pageSendComment }
                ) {
                    Icon(TrackletIcons.Send, contentDescription = null, modifier = Modifier.size(24.dp))
                }
            }
        }
    }
}

/** A laptop's: a bordered box of one line, which grows, with attach and send inside it. */
@Composable
private fun BoxedComment(doing: Doing, directory: Directory, actions: PageActions) {
    val shape = RoundedCornerShape(8.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.xs)
            .background(Tracklet.colors.input, shape)
            .border(1.dp, Tracklet.colors.borderStrong, shape)
            .padding(end = Space.xs),
        verticalAlignment = Alignment.Bottom
    ) {
        MarkupEditor(
            doing.comment,
            actions::writeComment,
            if (doing.replyTo == null) SharedWords.pageLeaveComment else SharedWords.pageReply,
            directory.members(),
            actions::mention,
            modifier = Modifier.weight(1f),
            fieldModifier = Modifier.heightIn(min = 44.dp, max = 160.dp).padding(Space.md),
            formatting = false,
            choicesAbove = true
        )
        DesktopButton({ actions.open(Overlay.Attach) }, glyph = TrackletIcons.Paperclip, name = SharedWords.pageAttach)
        DesktopButton(
            { if (doing.comment.isNotBlank()) actions.send() },
            glyph = TrackletIcons.Send,
            name = SharedWords.pageSendComment
        )
    }
}
