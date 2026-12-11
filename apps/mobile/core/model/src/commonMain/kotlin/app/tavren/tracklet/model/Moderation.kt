package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** Why something is reported to whoever runs the server. */
enum class ReportReason { Abuse, Spam, Illegal, Other }

/** The longest note a report takes, as the server counts. */
const val REPORT_NOTE_LIMIT = 1_000

/** Someone the signed-in person blocked. */
@Serializable
data class BlockedPerson(val id: String, val name: String)
