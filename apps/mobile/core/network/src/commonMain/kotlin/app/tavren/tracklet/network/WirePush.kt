/** Push registration and preferences as `/api/web` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.PushPlatform
import app.tavren.tracklet.model.PushPrefs
import kotlinx.serialization.Serializable

@Serializable
internal data class PushAnswer(val available: List<String>, val registered: Boolean) {
    /** A platform a newer server names, and this app does not know, is not this phone's. */
    fun platforms(): List<PushPlatform> =
        available.mapNotNull { word -> PushPlatform.entries.firstOrNull { it.name.lowercase() == word } }
}

@Serializable
internal data class PushBody(val platform: String, val token: String, val sandbox: Boolean)

@Serializable
internal data class PushPrefsBody(val kinds: Long) {
    fun toModel() = PushPrefs(kinds)
}
