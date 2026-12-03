/** Push registration and preferences as `/api/web` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import app.tavren.tracklet.model.SlackPrefs
import kotlinx.serialization.Serializable

@Serializable
internal data class PushAnswer(val available: List<String>, val registered: Boolean) {
    /** A platform a newer server names, and this app does not know, is not this phone's. */
    fun platforms(): List<PushPlatform> =
        available.mapNotNull { word -> PushPlatform.entries.firstOrNull { it.name.lowercase() == word } }
}

@Serializable
internal data class PushBody(val platform: String, val token: String, val sandbox: Boolean)

/** What is sent to one chat product, as the server adds it to the push preferences. */
@Serializable
internal data class ChatPrefBody(
    val provider: String,
    val available: Boolean = false,
    val linked: Boolean = false,
    val account: String? = null,
    /** Always sent: no default, so it is written even when 0. */
    val kinds: Long
)

/** `chat` is left out when the phone has nothing of it to say: the server then keeps it. */
@Serializable
internal data class PushPrefsBody(val kinds: Long, val chat: List<ChatPrefBody>? = null) {
    fun toModel() = PushPrefs(
        kinds,
        chat?.firstOrNull {
            it.provider == "slack" && it.available
        }?.let { SlackPrefs(it.linked, it.account, it.kinds) }
    )

    companion object {
        fun of(prefs: PushPrefs) =
            PushPrefsBody(prefs.kinds, prefs.slack?.let { listOf(ChatPrefBody("slack", kinds = it.kinds)) })
    }
}
