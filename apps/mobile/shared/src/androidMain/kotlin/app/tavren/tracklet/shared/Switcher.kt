package app.tavren.tracklet.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.designsystem.GlyphButton
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import org.koin.compose.koinInject

private val AppTab.icon: ImageVector
    get() = when (this) {
        AppTab.Inbox -> TrackletIcons.Inbox
        AppTab.MyIssues -> TrackletIcons.MyIssues
        AppTab.Favorites -> TrackletIcons.Star
        AppTab.Pinned, AppTab.Projects -> TrackletIcons.Projects
        AppTab.Views -> TrackletIcons.Views
        AppTab.Teams -> TrackletIcons.Teams
        AppTab.Cycles -> TrackletIcons.Cycle
        AppTab.Initiatives -> TrackletIcons.Estimate
        AppTab.Agent -> TrackletIcons.Agent
        AppTab.Triage -> TrackletIcons.Inbox
        AppTab.Archive -> TrackletIcons.Archive
        AppTab.Drafts -> TrackletIcons.Compose
        AppTab.Import -> TrackletIcons.Import
        AppTab.Dashboards -> TrackletIcons.Board
        AppTab.Timeline -> TrackletIcons.Calendar
        AppTab.Documents -> TrackletIcons.File
        AppTab.Search -> TrackletIcons.Search
    }

/** The glyph of a tab, for a bar the platform draws with these. */
fun tabIcon(tab: AppTab): ImageVector = tab.icon

/** What the switcher button opens: the workspace, the way to the settings and the places. */
@Composable
fun SwitcherMenu(current: AppTab, onChoose: (AppTab) -> Unit, onSettings: () -> Unit) {
    val session: SessionRepository = koinInject()
    val directory: DirectoryRepository = koinInject()
    val names by directory.directory.collectAsStateWithLifecycle(null)
    val state by session.state.collectAsStateWithLifecycle()
    val here = state as? SessionState.SignedIn
    var refused by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxWidth().padding(horizontal = Space.md, vertical = Space.sm)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                names?.workspaceName.orEmpty(),
                style = Tracklet.type.bodyStrong,
                color = Tracklet.colors.text,
                modifier = Modifier.weight(1f).padding(Space.md).semantics { heading() }
            )
            GlyphButton(TrackletIcons.Settings, SharedWords.navSettings, onSettings)
        }
        if (here != null && here.workspaces.size > 1) {
            here.workspaces.forEach { workspace ->
                val chosen = workspace.id == here.workspace.id
                Entry(workspace.name, TrackletIcons.Workspace, selected = chosen) {
                    // Not tied to the menu: the screens, and it, start over once there.
                    MainScope().launch {
                        refused = try {
                            session.switchTo(workspace.id)
                            null
                        } catch (failed: TrackletException) {
                            "${SharedWords.navNotOpened(workspace.name)} ${failed.failure.message()}"
                        }
                    }
                }
            }
            refused?.let {
                Text(
                    it,
                    style = Tracklet.type.secondary,
                    color = Tracklet.colors.danger,
                    modifier = Modifier.padding(horizontal = Space.md, vertical = Space.xs)
                )
            }
            HorizontalDivider(Modifier.padding(vertical = Space.sm), color = Tracklet.colors.borderSubtle)
        }
        // The pinned project has its own place in the bar.
        val hidden = setOf(
            AppTab.Pinned,
            AppTab.Search,
            AppTab.Cycles,
            AppTab.Initiatives,
            AppTab.Agent,
            AppTab.Triage,
            AppTab.Archive,
            AppTab.Drafts,
            AppTab.Import,
            AppTab.Dashboards,
            AppTab.Timeline,
            AppTab.Documents
        )
        AppTab.entries.filter { it !in hidden }.forEach { tab ->
            Entry(tab.title, tab.icon, selected = tab == current) { onChoose(tab) }
        }
    }
}

/** The menu filling a sheet of the platform's. */
@Composable
internal fun SwitcherSheet(current: AppTab, onChoose: (AppTab) -> Unit, onSettings: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Tracklet.colors.popover)
            .verticalScroll(rememberScrollState())
            .padding(top = Space.lg)
    ) {
        SwitcherMenu(current, onChoose, onSettings)
    }
}

@Composable
private fun Entry(label: String, image: ImageVector, selected: Boolean = false, onClick: () -> Unit) {
    val shape = RoundedCornerShape(24.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .then(if (selected) Modifier.background(Tracklet.colors.controlActive) else Modifier)
            .selectable(selected = selected, role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touch)
            .padding(horizontal = Space.md),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(image, contentDescription = null, tint = Tracklet.colors.text, modifier = Modifier.size(20.dp))
        Text(label, style = Tracklet.type.body, color = Tracklet.colors.text)
    }
}
