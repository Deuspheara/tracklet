package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** A step of a project that issues are grouped towards. */
@Serializable
data class Milestone(
    val id: String,
    val projectId: String,
    val name: String,
    /** The day it is due, counted since 1970-01-01. */
    val targetOn: Long? = null,
    val completed: Boolean = false
)

/** One day of a cycle: the issues in it, those started (finished ones too) and those finished. */
data class ProgressDay(val day: Long, val scope: Int, val started: Int, val completed: Int)

/** Your reminder of an issue; `at` is in milliseconds. */
data class Reminder(val id: String, val at: Long)

/** A flowchart as the server placed it, in the drawing's own units. */
@Serializable
data class Diagram(val width: Float, val height: Float, val boxes: List<DiagramBox>, val lines: List<DiagramLine>)

@Serializable
data class DiagramBox(val x: Float, val y: Float, val w: Float, val h: Float, val label: String, val shape: BoxShape)

@Serializable
enum class BoxShape { Box, Round, Choice }

/** `points` are the corners, each stretch horizontal or vertical. */
@Serializable
data class DiagramLine(val points: List<DiagramPoint>, val label: String, val arrow: Boolean)

@Serializable
data class DiagramPoint(val x: Float, val y: Float)

private const val ATTACHMENT = "attachment:"

/**
 * The attached file a link of a text points at: `attachment:<id>`, with `#<width>` for a picture
 * shown narrower.
 */
fun attachedFile(link: String): String? =
    link.takeIf { it.startsWith(ATTACHMENT) }?.removePrefix(ATTACHMENT)?.substringBefore('#')?.ifEmpty { null }

/** Whether the text of a diagram's lines is of a kind the server can draw. */
fun isFlowchart(source: String): Boolean = Regex("^\\s*(graph|flowchart)\\s").containsMatchIn(source)

/** What a link previews as: an icon is chosen by it when there is no thumbnail. */
enum class PreviewKind { Design, Video, Board }

/**
 * What the server says of a link to Figma, Loom, YouTube, Vimeo or Miro. `id` names its thumbnail,
 * which the server fetches: the app never asks the link itself.
 */
data class LinkPreview(
    val id: String,
    val provider: String,
    val providerName: String,
    val kind: PreviewKind,
    val title: String?,
    val author: String?,
    val hasThumbnail: Boolean
)
