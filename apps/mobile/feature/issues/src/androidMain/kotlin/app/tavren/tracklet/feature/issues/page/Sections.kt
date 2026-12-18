package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.FileMark
import app.tavren.tracklet.designsystem.FileMarkSide
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rememberReorder
import app.tavren.tracklet.designsystem.reorderable
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.fileSize
import app.tavren.tracklet.presentation.title

/** A quiet card of related things under a heading. */
@Composable
private fun Card(title: String, count: String? = null, rows: @Composable () -> Unit) {
    // A laptop's are plain rows under their heading, on no box.
    val fill = if (LocalLook.current == Look.Desktop) {
        Color.Transparent
    } else {
        Tracklet.colors.controlActive.copy(alpha = 0.5f)
    }
    Column(
        Modifier
            .fillMaxWidth()
            .padding(
                horizontal = if (fill ==
                    Color.Transparent
                ) {
                    Space.sm
                } else {
                    Space.screen
                },
                vertical = if (fill ==
                    Color.Transparent
                ) {
                    0.dp
                } else {
                    Space.sm
                }
            )
            .background(fill, RoundedCornerShape(14.dp))
            .padding(vertical = Space.sm)
    ) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.md, vertical = Space.xs),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                title,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier.semantics { heading() }
            )
            if (count != null) Text(count, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary)
        }
        rows()
    }
}

@Composable
private fun Entry(
    words: String,
    onClick: () -> Unit,
    detail: String? = null,
    onActions: (() -> Unit)? = null,
    chip: String? = null,
    modifier: Modifier = Modifier,
    mark: @Composable () -> Unit
) {
    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .combinedClickable(
                onClick = onClick,
                onLongClick = onActions,
                onLongClickLabel = onActions?.let { SharedWords.pageActions }
            )
            .heightIn(min = if (LocalLook.current == Look.Desktop) 32.dp else Space.touch)
            .padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        mark()
        Text(
            words,
            style = Tracklet.type.secondary,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        if (detail != null) Text(detail, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        if (chip != null) Chip(name = chip, onClick = null, label = chip)
    }
}

@Composable
private fun Status(directory: Directory, stateId: String) {
    val state = directory.state(stateId)
    StatusGlyph(state?.kind ?: StateKind.Backlog, state?.name.orEmpty())
}

@Composable
internal fun SubIssues(
    page: IssueDetail,
    directory: Directory,
    onOpen: (String) -> Unit,
    onMove: ((id: String, index: Int) -> Unit)? = null,
    onAdd: () -> Unit
) {
    val reorder = rememberReorder()
    val step = with(LocalDensity.current) { Space.touch.toPx() }
    val done = page.children.count { directory.state(it.stateId)?.kind == StateKind.Done }
    Card(SharedWords.pageSubIssues, "$done/${page.children.size}") {
        page.children.forEachIndexed { index, child ->
            // One filed here and not yet sent has no number.
            val words = if (child.identifier.isEmpty()) SharedWords.pageChildNotSent(child.title) else null
            val drag = if (onMove == null) {
                Modifier
            } else {
                Modifier.reorderable(reorder, child.id, index, page.children.size, step) { _, to ->
                    onMove(child.id, to)
                }
            }
            Entry(words ?: "${child.identifier}: ${child.title}", { onOpen(child.id) }, modifier = drag) {
                Status(directory, child.stateId)
            }
        }
        Entry(SharedWords.rowAddSubIssue, onAdd) { Mark(TrackletIcons.Plus) }
    }
}

@Composable
internal fun Relations(
    page: IssueDetail,
    directory: Directory,
    onOpen: (String) -> Unit,
    onActions: (relationId: String) -> Unit
) {
    Card(SharedWords.pageRelations) {
        page.relations.sortedBy { it.kind }.forEach { relation ->
            Entry(
                "${relation.issue.identifier}: ${relation.issue.title}",
                { onOpen(relation.issue.id) },
                detail = relation.kind.title(),
                onActions = { onActions(relation.id) }
            ) { Status(directory, relation.issue.stateId) }
        }
    }
}

/** Attached files and the code that names the issue. */
@Composable
internal fun Files(page: IssueDetail, onFile: (attachmentId: String) -> Unit) {
    val browser = LocalUriHandler.current
    Card(SharedWords.pageFiles) {
        page.attachments.forEach { file ->
            Entry(file.filename, { onFile(file.id) }, detail = fileSize(file.size)) {
                FileMark(file.filename, file.contentType, "attachment:${file.id}")
            }
        }
        page.codeLinks.forEach { link ->
            Entry(
                link.title.ifBlank { link.reference },
                // Only an address that leaves the app safely is opened.
                { if (link.url.startsWith("https://")) browser.openUri(link.url) }
            ) {
                // As wide as a file's mark when there are files above, so that the words line up.
                val side = if (page.attachments.isEmpty()) Modifier else Modifier.width(FileMarkSide)
                Box(side, contentAlignment = Alignment.Center) { Mark(TrackletIcons.PullRequest) }
            }
        }
    }
}

/** The branches people work on the issue in, each with how far it has got. */
@Composable
internal fun Branches(page: IssueDetail, directory: Directory) {
    val browser = LocalUriHandler.current
    Card(SharedWords.pageBranches) {
        page.branches.forEach { branch ->
            Entry(
                branch.branch,
                // Only an address that leaves the app safely is opened.
                { branch.linkUrl?.takeIf { it.startsWith("https://") }?.let(browser::openUri) },
                detail = directory.person(branch.userId)?.name,
                chip = branch.chipLabel
            ) { Mark(TrackletIcons.Code) }
        }
    }
}
