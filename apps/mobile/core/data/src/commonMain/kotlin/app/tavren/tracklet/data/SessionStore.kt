package app.tavren.tracklet.data

import app.tavren.tracklet.model.Account
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.WorkspaceRef
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/**
 * A session that outlives the process, and who it was for, so that the app opens on what it keeps
 * before the server has said anything.
 */
@Serializable
internal data class StoredSession(
    val server: String,
    val secret: String,
    val account: Account? = null,
    val workspace: WorkspaceRef? = null,
    val workspaces: List<WorkspaceRef> = emptyList()
)

/** A code that was asked for and not yet typed. */
@Serializable
data class PendingSignIn(val server: String, val email: String, val askedAtSeconds: Long)

private const val SESSION = "session"
private const val PENDING = "pending-sign-in"

/** The session and the pending sign-in, as the [Vault] holds them. */
internal class SessionStore(private val vault: Vault) {
    var session: StoredSession?
        get() = read(SESSION, StoredSession.serializer())
        set(value) = vault.write(SESSION, value?.let { Json.encodeToString(StoredSession.serializer(), it) })

    var pending: PendingSignIn?
        get() = read(PENDING, PendingSignIn.serializer())
        set(value) = vault.write(PENDING, value?.let { Json.encodeToString(PendingSignIn.serializer(), it) })

    /** A value another version wrote in another shape reads as absent. */
    private fun <T> read(name: String, shape: kotlinx.serialization.KSerializer<T>): T? = vault.read(name)?.let {
        try {
            Json.decodeFromString(shape, it)
        } catch (_: SerializationException) {
            null
        }
    }
}
