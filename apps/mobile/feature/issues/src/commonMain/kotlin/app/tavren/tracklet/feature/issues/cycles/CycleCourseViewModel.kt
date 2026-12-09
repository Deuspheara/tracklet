package app.tavren.tracklet.feature.issues.cycles

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.CyclesRepository
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The days of the cycle being looked at; empty until they arrive, and when they cannot be read. */
class CycleCourseViewModel(private val cycles: CyclesRepository) : ViewModel() {
    private val days = MutableStateFlow(emptyList<ProgressDay>())
    val state = days.asStateFlow()
    private var asking: Job? = null

    fun about(cycleId: String) {
        asking?.cancel()
        days.value = emptyList()
        asking = viewModelScope.launch {
            try {
                days.value = cycles.progress(cycleId)
            } catch (_: TrackletException) {
                // The chart is then drawn from what the app already knows.
            }
        }
    }
}
