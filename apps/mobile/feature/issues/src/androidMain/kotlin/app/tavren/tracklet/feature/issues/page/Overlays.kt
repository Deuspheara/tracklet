package app.tavren.tracklet.feature.issues.page

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import app.tavren.tracklet.designsystem.AttachCard
import app.tavren.tracklet.designsystem.ChoiceDialog
import app.tavren.tracklet.designsystem.ConfirmCard
import app.tavren.tracklet.designsystem.EmojiStrip
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PickerSearch
import app.tavren.tracklet.designsystem.PropertyPicker
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.feature.issues.describe.DescriptionEditor
import app.tavren.tracklet.model.RelationKind
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.formatMoment
import app.tavren.tracklet.presentation.offeredEmoji
import app.tavren.tracklet.presentation.offeredRelations
import app.tavren.tracklet.presentation.reminderChoices
import app.tavren.tracklet.presentation.title
import app.tavren.tracklet.presentation.unset

/** The card over the page, when one is open. */
@Composable
internal fun PageOverlay(state: IssuePageState, actions: PageActions, onOpen: (String) -> Unit) {
    val page = state.page ?: return
    val directory = state.directory ?: return
    val clock = LocalWallClock.current
    when (val overlay = state.doing.overlay) {
        null -> Unit

        is Overlay.Property -> PropertyPicker(
            overlay.property,
            page.issue,
            directory,
            actions::edit,
            actions::close,
            state.looked.milestones.filter { it.projectId == page.issue.projectId }
        )

        Overlay.AddProperty -> PickerCard(SharedWords.pageAddProperty, actions::close) {
            val missing = unset(page.issue)
            items(missing.size, key = { missing[it].name }) { index ->
                val property = missing[index]
                PickerRow(property.title, false, { actions.open(Overlay.Property(property)) })
            }
        }

        is Overlay.Reaction -> EmojiStrip(
            SharedWords.pageReaction,
            offeredEmoji.map { it.sign to it.name },
            { actions.react(overlay.commentId, it) },
            actions::close
        )

        is Overlay.SubIssue -> PickerCard(
            SharedWords.pageNewSubIssue,
            actions::close,
            search = PickerSearch(overlay.title, { actions.open(Overlay.SubIssue(it)) }, SharedWords.pageTitleField)
        ) {
            if (overlay.title.isNotBlank()) {
                item(key = "create") { PickerRow(SharedWords.pageCreateSubIssue, false, actions::addSubIssue) }
            }
        }

        Overlay.RelationKinds -> PickerCard(SharedWords.pageAddRelation, actions::close) {
            items(offeredRelations.size, key = { offeredRelations[it].name }) { index ->
                val kind = offeredRelations[index]
                PickerRow(kind.title(), false, { actions.open(Overlay.Related(kind)) })
            }
        }

        is Overlay.Related -> PickerCard(
            overlay.kind.title(),
            actions::close,
            search = PickerSearch(
                overlay.words,
                { actions.open(Overlay.Related(overlay.kind, it)) },
                SharedWords.pageSearchIssues
            )
        ) {
            val found = state.looked.candidates
            items(found.size, key = { found[it].id }) { index ->
                val issue = found[index]
                val status = directory.state(issue.stateId)
                PickerRow("${issue.identifier}: ${issue.title}", false, { actions.relate(issue) }, {
                    StatusGlyph(status?.kind ?: StateKind.Backlog, status?.name.orEmpty())
                })
            }
        }

        is Overlay.Relation -> page.relations.firstOrNull { it.id == overlay.id }?.let { relation ->
            PickerCard(relation.issue.identifier, actions::close) {
                item(key = "open") {
                    PickerRow(SharedWords.rowOpen, false, {
                        actions.close()
                        onOpen(relation.issue.id)
                    })
                }
                item(key = "remove") {
                    PickerRow(SharedWords.pageRemoveRelation, false, { actions.unrelate(relation.id) })
                }
            }
        }

        Overlay.Attach -> AttachCard(actions::attach, actions::close)

        Overlay.Describe -> DescriptionEditor(page.issue.id, actions::close)

        is Overlay.CommentActions -> page.comments.firstOrNull { it.id == overlay.id }?.let { comment ->
            if (comment.authorId == directory.myId) {
                PickerCard(SharedWords.pageYourComment, actions::close) {
                    item(key = "edit") {
                        PickerRow(SharedWords.pageEditComment, false, { actions.rewriteComment(comment) })
                    }
                    item(key = "delete") {
                        PickerRow(SharedWords.pageDeleteComment, false, {
                            actions.open(Overlay.DeleteComment(comment.id))
                        })
                    }
                }
            } else {
                OthersComment(comment, directory, actions)
            }
        }

        is Overlay.Report -> ReportCard(overlay, directory, actions)

        is Overlay.Block -> BlockCard(overlay, directory, actions)

        is Overlay.DeleteComment -> ConfirmCard(
            SharedWords.pageDeleteCommentAsk,
            SharedWords.pageCannotUndo,
            SharedWords.pageDeleteForGood,
            { actions.deleteComment(overlay.id) },
            actions::close,
            keep = SharedWords.pageKeepIt
        )

        is Overlay.Version -> VersionCard(state.looked.version, { actions.open(overlay) }, actions::close)

        Overlay.Remind -> ChoiceDialog(SharedWords.rowRemind, actions::close) {
            val choices = reminderChoices(clock.now())
            items(choices.size, key = { choices[it].first }) { index ->
                val (name, at) = choices[index]
                PickerRow(name, false, {
                    actions.remind(at, name)
                }, detail = formatMoment(at, clock.zone(), clock.today()))
            }
            state.looked.reminder?.let { reminder ->
                item(key = "forget") {
                    PickerRow(
                        SharedWords.pageRemoveReminder,
                        false,
                        actions::forgetReminder,
                        detail = formatMoment(reminder.at, clock.zone(), clock.today())
                    )
                }
            }
        }
    }
}
