/** A project's overview and what was written about it. */
package app.tavren.tracklet.feature.issues.project

import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Chip
import app.tavren.tracklet.designsystem.Dot
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PriorityGlyph
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.StatusGlyph
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.model.ProjectUpdate
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.formatDay
import app.tavren.tracklet.presentation.glyph
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.projectDates

/** How a project stands: what it is for and its properties. */
@Composable
internal fun Overview(state: ProjectState, onRefresh: () -> Unit) {
    Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
            val project = state.project
            if (project == null) {
                item(key = "empty") {
                    Waiting(state, "This project is no longer here".takeIf { state.missing }, onRefresh)
                }
                return@LazyColumn
            }
            item(key = "summary") {
                Text(
                    project.summary.ifBlank { "No description" },
                    style = Tracklet.type.body,
                    color = if (project.summary.isBlank()) Tracklet.colors.textTertiary else Tracklet.colors.text,
                    modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
                )
            }
            item(key = "properties") { Properties(project, state.directory) }
            if (project.issues > 0) item(key = "progress") { Progress(project) }
            failure(state, onRefresh)
        }
    }
}

/** What was written about a project, the newest first. */
@Composable
internal fun Updates(state: ProjectState, onRefresh: () -> Unit) {
    Refreshable(state.refreshing, onRefresh, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
            val updates = state.updates
            if (updates.isNullOrEmpty()) {
                item(key = "empty") { Waiting(state, "No updates yet".takeIf { updates != null }, onRefresh) }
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
        known ?: failure?.message() ?: "Loading…",
        modifier = Modifier.fillParentMaxSize(),
        loading = known == null && failure == null
    ) {
        if (failure != null) WordButton("Try again", onRefresh)
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.failure(state: ProjectState, onRefresh: () -> Unit) {
    val failure = state.failure ?: return
    item(key = "failure") {
        Row(Modifier.padding(horizontal = Space.screen), verticalAlignment = Alignment.CenterVertically) {
            Text(failure.message(), style = Tracklet.type.secondary, color = Tracklet.colors.danger)
            WordButton("Try again", onRefresh)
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
private fun Properties(project: ProjectInfo, directory: Directory?) {
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.sm)) {
        Text(
            "Properties",
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textTertiary,
            modifier = Modifier.padding(bottom = Space.sm).semantics { heading() }
        )
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalArrangement = Arrangement.spacedBy(Space.sm)
        ) {
            val status = project.status.label()
            Chip("Status: $status", null, status) { StatusGlyph(project.status.glyph(), status) }
            project.health?.let { health ->
                Chip("Health: ${health.label()}", null, health.label()) { Dot(health.color()) }
            }
            if (project.priority != Priority.None) {
                Chip("Priority: ${project.priority.label()}", null, project.priority.label()) {
                    PriorityGlyph(project.priority)
                }
            }
            directory?.person(project.leadId)?.let { lead ->
                Chip("Lead: ${lead.name}", null, lead.name) { Avatar(lead, size = Space.xl) }
            }
            projectDates(project, LocalWallClock.current.today())?.let { Chip("Dates: $it", null, it) }
            project.teamIds.mapNotNull { directory?.team(it) }.forEach { team ->
                Chip("Team: ${team.name}", null, team.key)
            }
            project.labelIds.mapNotNull { directory?.label(it) }.forEach { label ->
                Chip("Label: ${label.name}", null, label.name) { Dot(label.color) }
            }
        }
    }
}

@Composable
private fun Progress(project: ProjectInfo) {
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.md)) {
        Text(
            "${project.done} of ${project.issues} issues done",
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
                    "${author?.name ?: "Someone"} · ${ago(update.at, LocalWallClock.current.now())}",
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
