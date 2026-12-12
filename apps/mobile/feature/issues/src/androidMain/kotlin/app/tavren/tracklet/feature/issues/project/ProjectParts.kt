/** A project's overview and what was written about it. */
package app.tavren.tracklet.feature.issues.project

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.DateCard
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.glyph
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message

/** How a project stands: what it is for and its properties. */
@Composable
internal fun Overview(state: ProjectState, actions: ProjectActions) {
    val onRefresh = actions.refresh
    Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
            val project = state.project
            if (project == null) {
                item(key = "empty") {
                    val gone = stringResource(R.string.phone_project_gone)
                    Waiting(state, gone.takeIf { state.missing }, onRefresh)
                }
                return@LazyColumn
            }
            item(key = "summary") {
                Text(
                    project.summary.ifBlank { stringResource(R.string.phone_project_noDescription) },
                    style = Tracklet.type.body,
                    color = if (project.summary.isBlank()) Tracklet.colors.textTertiary else Tracklet.colors.text,
                    modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
                )
            }
            item(key = "properties") { Properties(project, state, actions) }
            if (project.issues > 0) item(key = "progress") { Progress(project) }
            failure(state, onRefresh)
        }
    }
}

/** What was written about a project, the newest first. */
@Composable
internal fun Updates(state: ProjectState, actions: ProjectActions) {
    val onRefresh = actions.refresh
    Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
            val updates = state.updates
            if (state.project != null) {
                item(key = "write") {
                    Box(Modifier.padding(horizontal = Space.md, vertical = Space.xs)) {
                        WordButton(stringResource(R.string.phone_project_writeUpdate), { actions.writing(true) })
                    }
                }
            }
            if (updates.isNullOrEmpty()) {
                item(key = "empty") {
                    val none = stringResource(R.string.phone_project_noUpdates)
                    Waiting(state, none.takeIf { updates != null }, onRefresh)
                }
                return@LazyColumn
            }
            items(updates, key = { it.id }) { Update(it, state.directory) }
            failure(state, onRefresh)
        }
    }
}

/** Why a tab shows nothing: what it knows, or that it is still asking, or cannot. */
@Composable
private fun androidx.compose.foundation.lazy.LazyItemScope.Waiting(
    state: ProjectState,
    known: String?,
    onRefresh: () -> Unit
) {
    val failure = state.failure
    Notice(
        known ?: failure?.message() ?: stringResource(R.string.phone_project_loading),
        modifier = Modifier.fillParentMaxSize(),
        loading = known == null && failure == null
    ) {
        if (failure != null) WordButton(stringResource(R.string.phone_project_tryAgain), onRefresh)
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.failure(state: ProjectState, onRefresh: () -> Unit) {
    val failure = state.failure ?: return
    item(key = "failure") {
        Row(Modifier.padding(horizontal = Space.screen), verticalAlignment = Alignment.CenterVertically) {
            Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
            WordButton(stringResource(R.string.phone_project_tryAgain), onRefresh)
        }
    }
}

@Composable
private fun Health.color(): Color = when (this) {
    Health.OnTrack -> Tracklet.colors.ok
    Health.AtRisk -> Tracklet.colors.warn
    Health.OffTrack -> Tracklet.colors.danger
}

@Composable
private fun Properties(project: ProjectInfo, state: ProjectState, actions: ProjectActions) {
    val directory = state.directory
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm)) {
        Text(
            stringResource(R.string.phone_project_properties),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.padding(bottom = Space.sm).semantics { heading() }
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            StatusChip(project, state.saving, actions.status)
            project.health?.let { health ->
                Chip(stringResource(R.string.phone_project_healthIs, health.label()), null, health.label()) {
                    Dot(health.color())
                }
            }
            if (project.priority != Priority.None) {
                Chip(
                    stringResource(R.string.phone_project_priorityIs, project.priority.label()),
                    null,
                    project.priority.label()
                ) {
                    PriorityGlyph(project.priority)
                }
            }
            LeadChip(project, directory, state.saving, actions.lead)
            DayChip(startWords, project.startOn, state.saving, actions.start)
            DayChip(targetWords, project.targetOn, state.saving, actions.target)
            project.teamIds.mapNotNull { directory?.team(it) }.forEach { team ->
                Chip(stringResource(R.string.phone_project_teamIs, team.name), null, team.key)
            }
            project.labelIds.mapNotNull { directory?.label(it) }.forEach { label ->
                Chip(stringResource(R.string.phone_project_labelIs, label.name), null, label.name) { Dot(label.color) }
            }
        }
    }
}

/** How far the project is, changed by pressing it. */
@Composable
private fun StatusChip(project: ProjectInfo, saving: Boolean, onPick: (ProjectStatus) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val status = project.status.label()
    Chip(stringResource(R.string.phone_project_statusIs, status), { open = true }.takeUnless { saving }, status) {
        StatusGlyph(project.status.glyph(), status)
    }
    if (open) {
        PickerCard(stringResource(R.string.phone_project_status), { open = false }) {
            items(ProjectStatus.entries) { choice ->
                PickerRow(choice.label(), choice == project.status, {
                    open = false
                    if (choice != project.status) onPick(choice)
                })
            }
        }
    }
}

@Composable
private fun LeadChip(project: ProjectInfo, directory: Directory?, saving: Boolean, onPick: (String?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val lead = directory?.person(project.leadId)
    val noLead = stringResource(R.string.phone_project_noLead)
    Chip(
        lead?.let { stringResource(R.string.phone_project_leadIs, it.name) }
            ?: stringResource(R.string.phone_project_leadNone),
        { open = true }.takeUnless { saving },
        lead?.name ?: noLead,
        quiet = lead == null,
        leading = lead?.let { person -> { Avatar(person, size = Space.xl) } }
    )
    if (open) {
        val choices = listOf<Pair<String?, String>>(null to noLead) +
            directory?.members(listOf(project.leadId)).orEmpty().map { it.id to it.name }
        PickerCard(stringResource(R.string.phone_project_lead), { open = false }) {
            items(choices) { (id, name) ->
                PickerRow(name, id == project.leadId, {
                    open = false
                    if (id != project.leadId) onPick(id)
                })
            }
        }
    }
}

/** What a day's chip says, for the start and for the target. */
private class DayWords(val title: Int, val valued: Int, val none: Int, val shown: Int, val add: Int)

private val startWords = DayWords(
    R.string.phone_project_startDate,
    R.string.phone_project_startDateIs,
    R.string.phone_project_startDateNone,
    R.string.phone_project_starts,
    R.string.phone_project_addStart
)

private val targetWords = DayWords(
    R.string.phone_project_targetDate,
    R.string.phone_project_targetDateIs,
    R.string.phone_project_targetDateNone,
    R.string.phone_project_targets,
    R.string.phone_project_addTarget
)

/** The start or target day: picked on a calendar, or cleared. */
@Composable
private fun DayChip(words: DayWords, day: Long?, saving: Boolean, onPick: (Long?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    var calendar by remember { mutableStateOf(false) }
    val today = LocalWallClock.current.today()
    val shown = day?.let { formatDay(it, today) }
    Chip(
        shown?.let { stringResource(words.valued, it) } ?: stringResource(words.none),
        { if (day == null) calendar = true else open = true }.takeUnless { saving },
        shown?.let { stringResource(words.shown, it) } ?: stringResource(words.add),
        quiet = day == null
    )
    if (open) {
        PickerCard(stringResource(words.title), { open = false }) {
            item {
                PickerRow(stringResource(R.string.phone_project_pickDay), false, {
                    open = false
                    calendar = true
                })
            }
            item {
                PickerRow(stringResource(R.string.phone_project_removeDate), false, {
                    open = false
                    onPick(null)
                })
            }
        }
    }
    if (calendar) {
        DateCard(day ?: today, {
            calendar = false
            if (it != day) onPick(it)
        }) { calendar = false }
    }
}

@Composable
private fun Progress(project: ProjectInfo) {
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.md)) {
        Text(
            stringResource(R.string.phone_project_done, project.done, project.issues),
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.padding(bottom = Space.sm)
        )
        LinearProgressIndicator(
            progress = { project.done.toFloat() / project.issues },
            modifier = Modifier.fillMaxWidth(),
            color = Tracklet.colors.statusDone,
            trackColor = Tracklet.colors.controlActive,
            drawStopIndicator = {}
        )
    }
}

@Composable
private fun Update(update: ProjectUpdate, directory: Directory?) {
    val author = directory?.person(update.authorId)
    Column(Modifier.fillMaxWidth()) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.md),
            verticalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                author?.let { Avatar(it) }
                Text(
                    "${author?.name ?: SharedWords.noticeSomeone} · ${ago(update.at, LocalWallClock.current.now())}",
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.textTertiary
                )
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.sm),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Dot(update.health.color())
                Text(update.health.label(), style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
            }
            if (update.body.isNotBlank()) {
                Text(update.body, style = Tracklet.type.body, color = Tracklet.colors.text)
            }
        }
        HorizontalDivider(color = Tracklet.colors.borderSubtle)
    }
}
