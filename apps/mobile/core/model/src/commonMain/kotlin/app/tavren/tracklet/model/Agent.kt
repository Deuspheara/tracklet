package app.tavren.tracklet.model

/** A conversation with the agent, as the list shows it. */
data class AgentChatSummary(
    val id: String,
    /** The first thing that was asked. */
    val title: String,
    val status: String,
    /** When it was last used, in milliseconds. */
    val usedAt: Long
) {
    val going: Boolean get() = isGoing(status)
}

/** What the agent can be asked for and what it may not do. */
data class AgentChats(val chats: List<AgentChatSummary>, val unavailable: String? = null)

/** A part of what the agent answered. */
sealed interface AgentBlock {
    data class Text(val text: String) : AgentBlock

    data class Thinking(val text: String) : AgentBlock

    /** A tool it used: `status` is where the call stands (`done`, `waiting`, `failed`, …). */
    data class Tool(val name: String, val status: String, val summary: String, val problem: String?) : AgentBlock

    /** A tool it is about to use. */
    data class Calling(val name: String) : AgentBlock
}

/** One question and what came of it. `live` is what is being written now. */
data class AgentTurn(
    val id: String,
    val prompt: String,
    val status: String,
    val problem: String?,
    val stoppedBy: String?,
    val createdAt: Long,
    val blocks: List<AgentBlock>,
    val live: List<AgentBlock>
) {
    val going: Boolean get() = isGoing(status)
}

data class AgentChat(val id: String, val turns: List<AgentTurn>)

/** Where a question went: the run that answers it and the chat it belongs to. */
data class AgentStart(val run: String, val chat: String)

private fun isGoing(status: String) = status == "queued" || status == "running" || status == "waiting"
