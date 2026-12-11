package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ChoiceDialog
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PlainField
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.model.Comment
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.ReportReason
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message

/** What can be done with a comment someone else wrote. */
@Composable
internal fun OthersComment(comment: Comment, directory: Directory, actions: PageActions) {
    val author = directory.blockable(comment.authorId)
    PickerCard(directory.person(comment.authorId)?.name ?: SharedWords.noticeSomeone, actions::close) {
        item(key = "report") {
            PickerRow(stringResource(R.string.phone_report_comment), false, {
                actions.askReport(comment.id, comment.authorId)
            })
        }
        if (author != null) {
            item(key = "block") {
                PickerRow(stringResource(R.string.phone_block_person, author.name), false, {
                    actions.askBlock(author.id)
                })
            }
        }
    }
}

/** Why, and what to add; once sent, whether to block the author too. */
@Composable
internal fun ReportCard(report: Overlay.Report, directory: Directory, actions: PageActions) {
    val title = stringResource(
        when {
            report.sent -> R.string.phone_report_sent
            report.commentId != null -> R.string.phone_report_comment
            else -> R.string.phone_report_issue
        }
    )
    ChoiceDialog(title, actions::close) {
        if (report.sent) {
            item(key = "thanks") { Words(stringResource(R.string.phone_report_thanks)) }
            directory.blockable(report.authorId)?.let { author ->
                item(key = "block") {
                    PickerRow(stringResource(R.string.phone_block_person, author.name), false, {
                        actions.askBlock(author.id)
                    })
                }
            }
            item(key = "done") { PickerRow(stringResource(R.string.phone_report_done), false, actions::close) }
            return@ChoiceDialog
        }
        item(key = "ask") { Words(stringResource(R.string.phone_report_reason)) }
        items(ReportReason.entries.size, key = { ReportReason.entries[it].name }) { index ->
            val reason = ReportReason.entries[index]
            PickerRow(stringResource(reason.words), reason == report.reason, {
                actions.writeReport(reason, report.note)
            })
        }
        item(key = "note") {
            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = Space.sm)
                    .background(Tracklet.colors.controlActive, RoundedCornerShape(16.dp))
                    .heightIn(min = 80.dp)
                    .padding(Space.md),
                contentAlignment = Alignment.TopStart
            ) {
                PlainField(
                    report.note,
                    { actions.writeReport(report.reason, it) },
                    stringResource(R.string.phone_report_note),
                    style = Tracklet.type.body,
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }
        report.failure?.let { item(key = "failure") { Refused(it) } }
        item(key = "send") {
            PrimaryButton(
                stringResource(R.string.phone_report_send),
                actions::sendReport,
                enabled = report.reason != null,
                busy = report.busy
            )
        }
    }
}

@Composable
internal fun BlockCard(asked: Overlay.Block, directory: Directory, actions: PageActions) {
    val name = directory.person(asked.userId)?.name ?: SharedWords.noticeSomeone
    val title = stringResource(R.string.phone_block_title, name)
    ChoiceDialog(title, actions::close) {
        item(key = "detail") { Words(stringResource(R.string.phone_block_detail)) }
        asked.failure?.let { item(key = "failure") { Refused(it) } }
        item(key = "confirm") {
            PrimaryButton(stringResource(R.string.phone_block_confirm), actions::block, busy = asked.busy)
        }
        item(key = "cancel") { PickerRow(stringResource(R.string.phone_block_cancel), false, actions::close) }
    }
}

private val ReportReason.words: Int
    get() = when (this) {
        ReportReason.Abuse -> R.string.phone_report_abuse
        ReportReason.Spam -> R.string.phone_report_spam
        ReportReason.Illegal -> R.string.phone_report_illegal
        ReportReason.Other -> R.string.phone_report_other
    }

@Composable
private fun Words(words: String) {
    Text(
        words,
        style = Tracklet.type.secondary,
        color = Tracklet.colors.textSecondary,
        modifier = Modifier.padding(horizontal = Space.md, vertical = Space.sm)
    )
}

@Composable
private fun Refused(failure: Failure) {
    Text(
        failure.message(),
        style = Tracklet.type.secondary,
        color = Tracklet.colors.danger,
        modifier = Modifier.padding(horizontal = Space.md, vertical = Space.sm)
    )
}
