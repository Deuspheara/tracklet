package app.tavren.tracklet.feature.issues.agent

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.AgentRepository
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.model.AgentChatSummary
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.presentation.SharedWords
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class AgentState(
    val chats: List<AgentChatSummary> = emptyList(),
    /** Why the agent cannot be asked, in the server's words; null when it can. */
    val unavailable: String? = null,
    /** Nothing has arrived yet. */
    val loading: Boolean = true,
    val failure: Failure? = null,
    /** The chat that is open; null is a new one, not begun. */
    val open: String? = null,
    val turns: List<AgentTurn> = emptyList(),
    /** A question is being sent. */
    val sending: Boolean = false,
    /** The most rows an approval may let through with it. */
    val batch: Int = 0,
    /** AI credits left; null while unknown, and on a server that counts none. */
    val credits: Long? = null
) {
    val last: AgentTurn? get() = turns.lastOrNull()

    /** An answer is being written or waits for something. */
    val going: Boolean get() = last?.going == true
}

/** How long to wait before looking at an answer that is being written, and at one that waits. */
private const val WRITING_MS = 600L
private const val WAITING_MS = 2_000L

/** The person's chats with the agent: the list, one chat with its answers as they are written, and asking. */
class AgentViewModel(private val agent: AgentRepository, private val announcements: Announcements) : ViewModel() {
    private val shown = MutableStateFlow(AgentState())
    val state: StateFlow<AgentState> = shown
    private var watching: Job? = null

    init {
        refresh()
    }

    fun refresh() {
        shown.update { it.copy(failure = null) }
        shown()
        viewModelScope.launch {
            try {
                val all = agent.chats()
                shown.update { it.copy(chats = all.chats, unavailable = all.unavailable, loading = false) }
            } catch (failed: TrackletException) {
                shown.update { it.copy(loading = false, failure = failed.failure) }
            }
        }
    }

    /** Ask what is left again: an answer spends some, here or elsewhere. */
    fun shown() {
        viewModelScope.launch {
            try {
                val left = agent.creditsLeft()
                shown.update { it.copy(credits = left) }
            } catch (_: TrackletException) {
                // The last count stays.
                return@launch
            }
        }
    }

    /** Open a chat, or with null begin a new one. */
    fun open(id: String?) {
        watching?.cancel()
        shown.update { it.copy(open = id, turns = emptyList(), sending = false) }
        if (id != null) viewModelScope.launch { reload(id) }
    }

    fun send(prompt: String) {
        val words = prompt.trim().ifEmpty { return }
        if (shown.value.sending || shown.value.going) return
        shown.update { it.copy(sending = true) }
        viewModelScope.launch {
            try {
                val start = agent.ask(words, shown.value.open)
                shown.update { it.copy(open = start.chat, sending = false) }
                reload(start.chat)
                refresh()
            } catch (failed: TrackletException) {
                shown.update { it.copy(sending = false) }
                announcements.say(Announcement(refusal(failed.failure)))
            }
        }
    }

    /** Stop the answer that is going on. */
    fun stop() {
        val run = shown.value.last?.takeIf { it.going }?.id ?: return
        viewModelScope.launch {
            try {
                agent.stop(run)
            } catch (_: TrackletException) {
                announcements.say(Announcement(SharedWords.agentNotStopped))
            }
        }
    }

    /** Allow what waits or refuse it; `batch` lets that many more rows of its kind through. */
    fun decide(approvalId: String, approve: Boolean, batch: Int? = null) {
        viewModelScope.launch {
            try {
                if (agent.decide(approvalId, approve, batch)) {
                    announcements.say(Announcement(SharedWords.agentChanged))
                }
                shown.value.open?.let { reload(it) }
            } catch (failed: TrackletException) {
                announcements.say(Announcement(refusal(failed.failure)))
            }
        }
    }

    /** Take back what the agent did in one call. */
    fun undo(callId: String) {
        viewModelScope.launch {
            try {
                agent.undo(callId)
                shown.value.open?.let { reload(it) }
            } catch (failed: TrackletException) {
                announcements.say(Announcement(refusal(failed.failure)))
            }
        }
    }

    private fun refusal(failure: Failure) = if (failure is Failure.Refused) failure.reason else SharedWords.agentNotSent

    /** Ask for the chat `id` again, and keep on while its last answer is being written. */
    private suspend fun reload(id: String) {
        try {
            val chat = agent.chat(id)
            shown.update { if (it.open == id) it.copy(turns = chat.turns, batch = chat.batch) else it }
        } catch (_: TrackletException) {
            // The next look tries again.
        }
        watch(id)
    }

    private fun watch(id: String) {
        if (watching?.isActive == true || !shown.value.going) return
        watching = viewModelScope.launch {
            while (shown.value.open == id && shown.value.going) {
                delay(if (shown.value.last?.status == "waiting") WAITING_MS else WRITING_MS)
                try {
                    val chat = agent.chat(id)
                    shown.update { if (it.open == id) it.copy(turns = chat.turns, batch = chat.batch) else it }
                } catch (_: TrackletException) {
                    // Tried again at the next look, a little later.
                    delay(WAITING_MS)
                }
            }
            if (shown.value.open == id) refresh()
        }
    }
}
