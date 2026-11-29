package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** Words being written, kept until they are sent. `base` names the text an edit started from. */
@Serializable
data class TextDraft(val text: String, val base: String = "", val mentions: List<Mention> = emptyList())
