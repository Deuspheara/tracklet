package app.tavren.tracklet.feature.issues.dashboards

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.PickerCard
import app.tavren.tracklet.designsystem.PickerRow
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.DashTile
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.title

private val slices = Grouping.entries - Grouping.None

private fun InsightMeasure.choice() = when (this) {
    InsightMeasure.Count -> SharedWords.dashboardsIssueCount
    InsightMeasure.Estimate -> SharedWords.dashboardsEstimatePoints
    else -> title()
}

private fun Grouping.words() = label().lowercase()

/** A laptop's chips under a chart's title, each opening the choices for it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ChartSettings(tile: DashTile, state: DashboardsState, onEdit: (TileEdit) -> Unit) {
    val at = tile.at
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
        Chip(SharedWords.dashboardsKind, tile.kind.label(), TileKind.entries.map { it to it.label() }, tile.kind) {
            onEdit(TileEdit.Kind(at, it))
        }
        val directory = state.directory
        val scopes = listOf<Pair<TileScope, String>>(TileScope.All to SharedWords.dashboardsAllIssues) +
            directory?.teams.orEmpty().map { TileScope.Team(it.id) to it.name } +
            directory?.projects.orEmpty().map { TileScope.Project(it.id) to it.name } +
            state.views.map { TileScope.View(it.id) to it.name }
        val scope = scopes.firstOrNull { it.first == tile.scope }?.second ?: tile.scopeWords(directory)
        Chip(SharedWords.dashboardsChipScope, scope, scopes, tile.scope) { onEdit(TileEdit.Scope(at, it)) }
        if (tile.kind != TileKind.Trend) {
            val measures = InsightMeasure.entries.map { it to it.choice() }
            Chip(SharedWords.insightsMeasure, tile.measure.choice(), measures, tile.measure) {
                onEdit(TileEdit.Measure(at, it))
            }
        }
        if (tile.kind == TileKind.Columns) {
            val by = tile.slice?.let { SharedWords.dashboardsBy(it.words()) } ?: SharedWords.dashboardsByLabel
            Chip(SharedWords.viewGroupBy, by, slices.map { it to SharedWords.dashboardsBy(it.words()) }, tile.slice) {
                onEdit(TileEdit.Slice(at, it))
            }
            val splits = listOf(Grouping.None to SharedWords.dashboardsNoSplit) +
                slices.map { it to SharedWords.dashboardsSplitBy(it.words()) }
            val split = tile.segment ?: Grouping.None
            Chip(SharedWords.dashboardsSplit, splits.first { it.first == split }.second, splits, split) {
                onEdit(TileEdit.Segment(at, it))
            }
        }
    }
}

@Composable
private fun <T> Chip(title: String, words: String, choices: List<Pair<T, String>>, chosen: T?, onPick: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    DesktopButton({ open = true }, label = words, outlined = true)
    if (open) {
        PickerCard(title, { open = false }) {
            items(choices.size) { index ->
                val (value, label) = choices[index]
                PickerRow(label, value == chosen, {
                    open = false
                    if (value != chosen) onPick(value)
                })
            }
        }
    }
}

/** The "..." of a chart. */
@Composable
internal fun ChartMenu(at: Int, onEdit: (TileEdit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    DesktopButton({
        open = true
    }, glyph = TrackletIcons.More, name = SharedWords.dashboardsChartActions, compact = true)
    if (open) {
        val actions = listOf(
            SharedWords.rowDuplicate to TileEdit.Duplicate(at),
            SharedWords.dashboardsMoveEarlier to TileEdit.Move(at, -1),
            SharedWords.dashboardsMoveLater to TileEdit.Move(at, 1),
            SharedWords.dashboardsRemoveChart to TileEdit.Remove(at)
        )
        PickerCard(SharedWords.dashboardsChartActions, { open = false }) {
            items(actions.size) { index ->
                val (label, edit) = actions[index]
                PickerRow(label, false, {
                    open = false
                    onEdit(edit)
                })
            }
        }
    }
}
