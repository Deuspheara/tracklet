/** What a team deleted or archived, on a wide window, with a way to bring an issue back. */
package app.tavren.tracklet.feature.issues.archive

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.HoverRow
import app.tavren.tracklet.designsystem.LaptopRefresh
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.PutAway
import app.tavren.tracklet.model.PutAwayIssue
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.ago
import app.tavren.tracklet.presentation.message
import app.tavren.tracklet.presentation.now
import org.koin.compose.viewmodel.koinViewModel

/** What the archive page asks of its model. */
internal data class ArchiveActions(
    val choose: (String) -> Unit = {},
    val unarchive: (String) -> Unit = {},
    val restore: (String) -> Unit = {},
    val refresh: () -> Unit = {}
)

@Composable
fun ArchiveScreen(model: ArchiveViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) { ArchiveActions(model::choose, model::unarchive, model::restore, model::refresh) }
    ArchiveContent(state, actions, now = null)
}

/** `now` is the moment the times are told from; null for the present. */
@Composable
internal fun ArchiveContent(state: ArchiveState, actions: ArchiveActions, now: Long?) {
    Screen {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader(SharedWords.navArchive, TrackletIcons.Archive) {
                if (state.teams.size > 1) {
                    CapsuleChoice(state.teams.map { it.id to it.name }, state.team.orEmpty(), actions.choose)
                }
                LaptopRefresh(actions.refresh)
            }
            val failure = state.failure
            val archive = state.archive
            when {
                state.loading -> Notice(SharedWords.pageLoading, loading = true)
                failure != null -> Notice(failure.message()) { WordButton(SharedWords.listRetry, actions.refresh) }
                state.team == null -> Notice(SharedWords.triageNoTeam)
                archive == null || archive.isEmpty -> Notice(SharedWords.archiveEmpty)
                else -> Refreshable(state.loading, actions.refresh) { Archived(archive, actions, now) }
            }
        }
    }
}

@Composable
private fun Archived(archive: TeamArchive, actions: ArchiveActions, now: Long?) {
    LazyColumn(Modifier.fillMaxSize()) {
        section(SharedWords.archiveIssues, archive.issues, actions.unarchive, now)
        section(
            SharedWords.archiveDeleted,
            archive.deleted,
            actions.restore,
            now,
            SharedWords.archiveKept(archive.keptDays)
        )
        away(SharedWords.archiveProjects, archive.projects, now)
        away(SharedWords.archiveCycles, archive.cycles, now)
    }
}

private fun LazyListScope.section(
    title: String,
    issues: List<PutAwayIssue>,
    bringBack: (String) -> Unit,
    now: Long?,
    note: String? = null
) {
    if (issues.isEmpty()) return
    item(key = "title:$title") { Heading(title, note) }
    items(issues.size, key = { "$title:${issues[it].id}" }) { i ->
        val issue = issues[i]
        Line(issue.identifier, issue.title, ago(issue.at, now ?: now())) {
            if (LocalLook.current == Look.Desktop) {
                DesktopButton({ bringBack(issue.id) }, label = SharedWords.pageRestore)
            } else {
                WordButton(SharedWords.pageRestore, { bringBack(issue.id) })
            }
        }
    }
}

private fun LazyListScope.away(title: String, rows: List<PutAway>, now: Long?) {
    if (rows.isEmpty()) return
    item(key = "title:$title") { Heading(title, null) }
    items(rows.size, key = { "$title:${rows[it].id}" }) { i ->
        val row = rows[i]
        Line("", row.name, ago(row.at, now ?: now())) {}
    }
}

@Composable
private fun Heading(title: String, note: String?) {
    Column(Modifier.padding(horizontal = Space.screen, vertical = Space.sm).semantics { heading() }) {
        Text(title, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
        if (note != null) Text(note, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
    }
}

@Composable
private fun Line(identifier: String, title: String, at: String, action: @Composable () -> Unit) {
    if (LocalLook.current == Look.Desktop) {
        HoverRow(actions = { action() }) {
            Text(identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            Text(title, Modifier.weight(1f), style = Tracklet.type.body, color = Tracklet.colors.text, maxLines = 1)
            Text(at, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        return
    }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.xs),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (identifier.isNotEmpty()) {
            Text(identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        Text(title, Modifier.weight(1f), style = Tracklet.type.body, color = Tracklet.colors.text, maxLines = 2)
        Text(at, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        action()
    }
}
