package app.tavren.tracklet.model

/**
 * Where the platform keeps small secrets for the app: the iOS Keychain, or preferences encrypted
 * with a key of the Android Keystore. A value that cannot be read back reads as absent.
 */
interface Vault {
    fun read(name: String): String?

    /** `null` forgets the value. */
    fun write(name: String, value: String?)
}
