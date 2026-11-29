package app.tavren.tracklet.feature.auth

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.SessionRepository
import kotlinx.coroutines.launch

/** What can be done about a kept session that could not be taken up. */
class EntryViewModel(private val session: SessionRepository) : ViewModel() {
    val state = session.state

    // Here and not in the screen: the screen is gone as soon as the retry starts.
    fun retry() {
        viewModelScope.launch { session.restore() }
    }

    fun checkAgain() {
        viewModelScope.launch { session.check() }
    }

    fun logOut() {
        viewModelScope.launch { session.signOut() }
    }
}
