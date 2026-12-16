package app.tavren.tracklet.model

/**
 * The key Android carries to a person's next phone, which signs them in there without a gesture
 * (Restore Credentials). `options` and the answers are WebAuthn's JSON.
 */
interface RestoreKeys {
    /** The server a key brought from another phone signs in to; null where there are no such keys. */
    val server: String?

    /** Make this phone's key; null when the phone cannot. */
    suspend fun create(options: String): String?

    /** Answer with the key that came with the phone; null when there is none. Throws to be asked again. */
    suspend fun answer(options: String): String?

    suspend fun clear()
}

/** iOS needs none: its keychain carries the session. */
object NoRestoreKeys : RestoreKeys {
    override val server: String? = null
    override suspend fun create(options: String): String? = null
    override suspend fun answer(options: String): String? = null
    override suspend fun clear() = Unit
}
