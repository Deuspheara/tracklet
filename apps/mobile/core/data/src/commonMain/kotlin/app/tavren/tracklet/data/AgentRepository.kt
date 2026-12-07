package app.tavren.tracklet.data

import app.tavren.tracklet.model.AgentChat
import app.tavren.tracklet.model.AgentChats
import app.tavren.tracklet.model.AgentStart
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** The agent's chats, asked of the server each time: an answer is written while it is looked at. */
interface AgentRepository {
    suspend fun chats(): AgentChats

    suspend fun chat(id: String): AgentChat

    /** Ask something in the chat `chatId`, or in a new chat when it is null. */
    suspend fun ask(prompt: String, chatId: String?): AgentStart

    /** Stop the answer of run `runId`. */
    suspend fun stop(runId: String)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultAgentRepository(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) :
    AgentRepository {
    override suspend fun chats(): AgentChats {
        val place = places.require()
        return fetches.owned { api.agentChats(place.workspace) }
    }

    override suspend fun chat(id: String): AgentChat {
        val place = places.require()
        return fetches.owned { api.agentChat(place.workspace, id) }
    }

    override suspend fun ask(prompt: String, chatId: String?): AgentStart {
        val place = places.require()
        return fetches.owned { api.askAgent(place.workspace, prompt, chatId, Uuid.random().toString()) }
    }

    override suspend fun stop(runId: String) {
        val place = places.require()
        fetches.owned { api.stopAgent(place.workspace, runId, Uuid.random().toString()) }
    }
}
