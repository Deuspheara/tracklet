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
    data class Tool(
        val name: String,
        val status: String,
        val summary: String,
        val problem: String?,
        /** The call, to undo it by. */
        val call: String? = null,
        val canUndo: Boolean = false,
        /** What it waits to be allowed to do. */
        val approval: AgentApproval? = null,
        /** What it found or did, when that is something to show. */
        val result: AgentResult? = null
    ) : AgentBlock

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

/** The most rows a person may let one approval cover is `batch`, as the workspace sets it. */
data class AgentChat(val id: String, val turns: List<AgentTurn>, val batch: Int = 0)

/** Something the agent waits to do until a person says yes. */
data class AgentApproval(
    val id: String,
    /** Why a person is asked: `external`, `destructive`, `every_write`, `limit` or `changed`. */
    val why: String,
    val summary: String,
    /** `read`, `write`, `destructive` or `external`. */
    val effect: String,
    val inRun: Boolean,
    val requestedFor: String,
    val requestedName: String?,
    /** In milliseconds. */
    val expiresAt: Long,
    /** The person may not read what it touches, so can only refuse. */
    val hidden: Boolean
) {
    /** More rows of the same kind in the run may be allowed with it. */
    val canBatch: Boolean get() = inRun && effect == "write"
}

data class AgentIssue(
    val identifier: String,
    val title: String,
    val state: String?,
    val assignee: String?,
    val project: String?
)

data class AgentProject(val name: String, val status: String?, val done: Int?, val issues: Int?)

/** What a tool answered, as far as there is a card for it. */
sealed interface AgentResult {
    data class Issues(val issues: List<AgentIssue>, val total: Int) : AgentResult

    data class Names(val names: List<String>) : AgentResult

    data class Projects(val projects: List<AgentProject>) : AgentResult
}

/** Where a question went: the run that answers it and the chat it belongs to. */
data class AgentStart(val run: String, val chat: String)

private fun isGoing(status: String) = status == "queued" || status == "running" || status == "waiting"
