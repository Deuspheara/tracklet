package app.tavren.tracklet.feature.issues.list

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.InsightsRepository
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Which analysis shows. */
enum class InsightsTab { Breakdown, Trend }

data class InsightsState(
    val measure: InsightMeasure = InsightMeasure.Count,
    /** What the bars are of. */
    val by: Grouping = Grouping.Status,
    /** What each bar is split in, if it is. */
    val segment: Grouping? = null,
    val tab: InsightsTab = InsightsTab.Breakdown,
    /** What was last answered, kept while the next is asked for. */
    val insights: Insights? = null,
    val loading: Boolean = true,
    val failure: Failure? = null
)

/**
 * The figures about the issues of one list, beside it. The server counts them from every issue the
 * list holds, so they do not depend on how many pages the phone has read.
 */
class InsightsViewModel(private val from: InsightsRepository) : ViewModel() {
    private val shown = MutableStateFlow(InsightsState())
    val state: StateFlow<InsightsState> = shown

    private var asked: IssueQuery? = null
    private var job: Job? = null

    /** The list now shows these issues: ask for their figures, unless that is what was asked. */
    fun about(query: IssueQuery) {
        if (query == asked && shown.value.failure == null) return
        asked = query
        ask()
    }

    fun refresh() = ask()

    fun measure(measure: InsightMeasure) = change { it.copy(measure = measure) }

    fun splitBy(by: Grouping) = change { current ->
        // A split of the bars by what they are of says nothing.
        current.copy(by = by, segment = current.segment.takeIf { it != by })
    }

    fun segmentBy(segment: Grouping?) = change { current ->
        current.copy(segment = segment.takeIf { it != current.by })
    }

    fun tab(tab: InsightsTab) = shown.update { it.copy(tab = tab) }

    private fun change(edit: (InsightsState) -> InsightsState) {
        val before = shown.value
        shown.update(edit)
        if (shown.value.asks() != before.asks()) ask()
    }

    private fun InsightsState.asks() = Triple(measure, by, segment)

    private fun ask() {
        val query = asked ?: return
        val now = shown.value
        job?.cancel()
        shown.update { it.copy(loading = true, failure = null) }
        job = viewModelScope.launch {
            try {
                // Durations are of whole issues: they have no parts to add up.
                val segment = now.segment.takeIf { !now.measure.duration }
                val answer = from.insights(query, now.measure, now.by, segment)
                shown.update { it.copy(insights = answer, loading = false) }
            } catch (failed: TrackletException) {
                shown.update { it.copy(loading = false, failure = failed.failure) }
            }
        }
    }
}
