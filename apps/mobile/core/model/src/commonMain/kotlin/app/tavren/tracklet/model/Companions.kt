package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/**
 * What a person's avatar is drawn from: a character and a face, on their colour. The words are the
 * server's (`user_avatar`), in the order the pickers show them.
 */
@Serializable
data class AvatarLook(val character: String, val face: String)

/** The words of the "Compagnons" avatars and project icons, and the defaults the server gives. */
object Companions {
    /** In picker order, left to right. */
    val characters = listOf("cat", "blob", "peach", "sprout", "robot", "ghost")

    val faces = listOf("wink", "smile", "happy", "owl", "visor", "wow")

    /** Phosphor names, in picker order, row by row. */
    val icons = listOf(
        "device-mobile", "bug", "rocket-launch", "globe", "palette", "hard-drives",
        "lightbulb", "image", "lock", "chat-circle", "megaphone", "star"
    )

    /** The nine colours the pickers offer, as `#rrggbb`. */
    val swatches = listOf(
        "#3c7fdd", "#573cdd", "#b43cdd", "#dd3c8c", "#dd643c", "#ddb43c", "#71dd3c", "#3cddb4", "#3cb4dd"
    )

    /** What the server gives a person who has chosen nothing, so that every device draws the same. */
    fun look(id: String, agent: Boolean = false): AvatarLook {
        val n = number(id)
        val face = faces[((n / characters.size) % faces.size).toInt()]
        return AvatarLook(if (agent) "robot" else characters[(n % characters.size).toInt()], face)
    }

    /** The icon of a project that has chosen none. */
    fun icon(id: String): String = icons[(number(id) % icons.size).toInt()]

    /** An icon, or the default when a newer server names one this app does not draw. */
    fun knownIcon(word: String?, id: String): String = word?.takeIf { it in icons } ?: icon(id)

    fun knownLook(character: String?, face: String?, id: String, agent: Boolean = false): AvatarLook {
        val fallback = look(id, agent)
        return AvatarLook(
            character?.takeIf { it in characters } ?: fallback.character,
            face?.takeIf { it in faces } ?: fallback.face
        )
    }

    /**
     * The last 4 bytes of the id as a big-endian number; an id that is no uuid still gives one. Not
     * the first ones: a UUIDv7 opens with the time, so things made together would look alike.
     */
    private fun number(id: String): Long {
        val hex = id.filter { it != '-' }.takeLast(8)
        return hex.toLongOrNull(16) ?: id.fold(7L) { a, c -> (a * 31 + c.code) and 0xFFFFFFFFL }
    }
}
