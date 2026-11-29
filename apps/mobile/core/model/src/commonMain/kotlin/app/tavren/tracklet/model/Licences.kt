package app.tavren.tracklet.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Something the app ships with: a library, or what comes inside one. */
@Serializable
data class ShippedLibrary(
    val name: String,
    /** The libraries of that name, when it is a group of them. */
    val parts: List<String> = emptyList(),
    val licence: String,
    /** Which of the list's texts is its licence. */
    val text: Int
)

/** The list a build writes of what it ships with, and each licence's whole text. */
@Serializable
data class ShippedLicences(val libraries: List<ShippedLibrary> = emptyList(), val texts: List<String> = emptyList()) {
    fun textOf(library: ShippedLibrary): String = texts.getOrElse(library.text) { "" }

    companion object {
        fun read(json: String): ShippedLicences = Json.decodeFromString(serializer(), json)
    }
}
