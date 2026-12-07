package app.tavren.tracklet.feature.compose

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class DraftsState(
    /** The draft of a new issue left on the phone, if there is one with something in it. */
    val draft: KeptDraft? = null,
    val loading: Boolean = true
)

/** The draft of a new issue that was left unfiled: to take up again or to throw away. */
class DraftsViewModel(private val kept: KeptDrafts) : ViewModel() {
    private val shown = MutableStateFlow(DraftsState())
    val state: StateFlow<DraftsState> = shown

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            val draft = kept.read()?.takeIf { it.issue.title.isNotBlank() || it.description.isNotBlank() }
            shown.update { DraftsState(draft, loading = false) }
        }
    }

    fun discard() {
        viewModelScope.launch {
            kept.write(null)
            shown.update { DraftsState(null, loading = false) }
        }
    }
}
