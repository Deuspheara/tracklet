/** The agent's chats as `/workspaces/{id}/ai` gives them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChatSummary
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
import app.tavren.tracklet.model.AgentTurn
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull

private fun JsonElement?.obj(): JsonObject? = this as? JsonObject

private fun JsonElement?.list(): List<JsonObject> = (this as? JsonArray).orEmpty().mapNotNull { it.obj() }

private fun JsonElement?.words(): String? = (this as? JsonPrimitive)?.contentOrNull

/** What a tool's preview says in a line; the server writes it as a string. */
private fun JsonObject.line(field: String): String = this[field].words().orEmpty()

internal fun JsonObject.toAgentChats(): AgentChats = AgentChats(
    chats = this["chats"].list().mapNotNull { chat ->
        val id = chat["id"].words() ?: return@mapNotNull null
        AgentChatSummary(
            id = id,
            title = chat.line("title"),
            status = chat.line("status"),
            usedAt = (chat["used_at"] as? JsonPrimitive)?.longOrNull ?: 0
        )
    },
    unavailable = this["unavailable"].words()
)

private fun JsonObject.toBlock(): AgentBlock? = when (this["type"].words()) {
    "text" -> AgentBlock.Text(line("text"))

    "thinking" -> AgentBlock.Thinking(line("text"))

    "calling" -> AgentBlock.Calling(line("name"))

    "tool" -> AgentBlock.Tool(
        line("name"),
        line("status"),
        line("summary"),
        this["problem"].words(),
        call = this["call"].words(),
        canUndo = (this["can_undo"] as? JsonPrimitive)?.booleanOrNull == true,
        approval = this["approval"].obj()?.toAgentApproval(),
        result = if (line("status") == "done") this["result"].toAgentResult() else null
    )

    else -> null
}

internal fun JsonObject.toAgentChat(): AgentChat = AgentChat(
    id = line("id"),
    turns = this["turns"].list().mapNotNull { turn ->
        val id = turn["id"].words() ?: return@mapNotNull null
        AgentTurn(
            id = id,
            prompt = turn.line("prompt"),
            status = turn.line("status"),
            problem = turn["problem"].words(),
            stoppedBy = turn["stopped_by"].words(),
            createdAt = (turn["created_at"] as? JsonPrimitive)?.longOrNull ?: 0,
            blocks = turn["blocks"].list().mapNotNull { it.toBlock() },
            live = turn["live"].list().mapNotNull { it.toBlock() }
        )
    },
    batch = (this["batch"] as? JsonPrimitive)?.intOrNull ?: 0
)

internal fun JsonObject.toAgentStart(): AgentStart? {
    val run = line("id").ifEmpty { return null }
    return AgentStart(run, line("chat").ifEmpty { run })
}
