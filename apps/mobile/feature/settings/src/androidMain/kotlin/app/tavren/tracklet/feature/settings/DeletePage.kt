/** Deleting the account: what goes and what stays, what must be done first, then a mailed code. */
package app.tavren.tracklet.feature.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import app.tavren.tracklet.designsystem.CodeField
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.ScreenLoading
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.model.DeletionPreview
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message

private fun LazyListScope.words(key: String, words: String, strong: Boolean = false, danger: Boolean = false) {
    item(key = key) {
        Text(
            words,
            style = if (strong) Tracklet.type.bodyStrong else Tracklet.type.secondary,
            color = when {
                danger -> Tracklet.colors.danger
                strong -> Tracklet.colors.text
                else -> Tracklet.colors.textSecondary
            },
            modifier = Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.xs)
        )
    }
}

private fun LazyListScope.heading(key: String, words: String) {
    item(key = key) {
        Text(
            words,
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.padding(start = Space.screen, end = Space.screen, top = Space.lg, bottom = Space.xs)
        )
    }
}

@Composable
internal fun DeletePage(state: SettingsState, actions: SettingsActions) {
    val deletion = state.deletion
    val preview = deletion.preview
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
        if (preview == null) {
            val failure = state.failure
            if (failure == null) {
                item(key = "loading") {
                    Box(Modifier.fillMaxWidth().padding(Space.xxl), contentAlignment = Alignment.Center) {
                        ScreenLoading()
                    }
                }
            } else {
                words("loading", failure.message(), danger = true)
                item(key = "again") {
                    WordButton(stringResource(R.string.phone_settings_tryAgain), actions.loadDeletion)
                }
            }
            return@LazyColumn
        }
        words("intro", SharedWords.deleteIntro, strong = true)
        heading("goes", SharedWords.deleteGoes)
        items(DeletionWords.goes(preview), key = { "goes-$it" }) { line -> Bullet(line) }
        heading("stays", SharedWords.deleteStays)
        words("stays-words", DeletionWords.stays(preview))
        blockers(preview, state, actions)
        confirm(state, actions)
    }
}

/** What must be done before anything can be deleted, and the workspaces that go too. */
private fun LazyListScope.blockers(preview: DeletionPreview, state: SettingsState, actions: SettingsActions) {
    if (preview.handovers.isNotEmpty()) {
        heading("handover", SharedWords.deleteHandover)
        preview.handovers.forEach { workspace ->
            words("handover-${workspace.id}", DeletionWords.handover(workspace))
            item(key = "members-${workspace.id}") {
                WordButton(SharedWords.deleteMembers, {
                    actions.browse(DeletionWords.membersAddress(state.signed.server, workspace))
                })
            }
        }
    }
    if (preview.lone.isEmpty()) return
    heading("lone", SharedWords.deleteLone)
    if (preview.loneUnsupported) {
        preview.lone.forEach { words("lone-${it.id}", it.name, strong = true) }
        words("lone-unsupported", SharedWords.deleteUnsupported, danger = true)
        item(key = "support") { WordButton(SharedWords.deleteSupport, { actions.browse(state.signed.supportAddress) }) }
        return
    }
    words("lone-note", SharedWords.deleteLoneNote)
    preview.lone.forEach { workspace ->
        item(key = "tick-${workspace.id}") {
            TickRow(DeletionWords.lone(workspace), workspace.id in state.deletion.ticked) { actions.tick(workspace.id) }
        }
    }
}

/** Ask for the code, type it, delete. */
private fun LazyListScope.confirm(state: SettingsState, actions: SettingsActions) {
    val deletion = state.deletion
    if (deletion.blocked) return
    heading("confirm", SharedWords.deleteConfirm)
    deletion.refusal?.let { words("refusal", DeletionWords.refusal(it), danger = true) }
    state.failure?.let { words("failure", it.message(), danger = true) }
    if (!deletion.codeSent) {
        item(key = "send") {
            Box(Modifier.padding(horizontal = Space.screen, vertical = Space.sm)) {
                PrimaryButton(
                    SharedWords.deleteSendCode,
                    actions.sendDeletionCode,
                    enabled = deletion.canSendCode,
                    busy = deletion.busy
                )
            }
        }
        return
    }
    words("code-words", DeletionWords.code(state.signed.email))
    item(key = "code") {
        val focus = remember { FocusRequester() }
        Column(
            Modifier.padding(horizontal = Space.screen, vertical = Space.sm),
            verticalArrangement = Arrangement.spacedBy(Space.md)
        ) {
            CodeField(
                deletion.code,
                actions.deletionCode,
                focus,
                refused = state.failure != null,
                enabled = !deletion.busy,
                length = DELETION_CODE_DIGITS
            )
            PrimaryButton(
                SharedWords.deleteDelete,
                actions.deleteAccount,
                enabled = deletion.canDelete,
                busy = deletion.busy,
                colors = ButtonDefaults.buttonColors(
                    containerColor = Tracklet.colors.danger,
                    contentColor = Tracklet.colors.accentFg,
                    disabledContainerColor = Tracklet.colors.controlActive,
                    disabledContentColor = Tracklet.colors.textQuaternary
                )
            )
            WordButton(SharedWords.deleteSendAgain, actions.sendDeletionCode, enabled = !deletion.busy, quiet = true)
        }
    }
}

@Composable
private fun Bullet(line: String) {
    Text(
        "•  $line",
        style = Tracklet.type.secondary,
        color = Tracklet.colors.textSecondary,
        modifier = Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.xs)
    )
}

@Composable
private fun TickRow(label: String, ticked: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(value = ticked, role = Role.Checkbox, onValueChange = { onToggle() })
            .padding(horizontal = Space.screen, vertical = Space.sm)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Checkbox(checked = ticked, onCheckedChange = null)
        Text(label, style = Tracklet.type.body, color = Tracklet.colors.text, modifier = Modifier.weight(1f))
    }
}
