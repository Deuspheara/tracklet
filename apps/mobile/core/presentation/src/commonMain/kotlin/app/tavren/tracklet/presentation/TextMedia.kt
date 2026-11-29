package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Diagram

/** What a text shows that is not in it. The app provides it; without it, names stand in. */
interface TextMedia {
    /** An address the file a link names can be had from now, or null. */
    suspend fun address(link: String): String?

    /** The drawing of a diagram written as text, or null when there is none to show. */
    suspend fun diagram(source: String): Diagram?
}
