/** Cycles as `/api/web` writes them. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.Progress
import app.tavren.tracklet.model.RolledOver
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
internal data class CycleSummaryDto(
    val id: String,
    @SerialName("team_id") val teamId: String,
    val number: Long,
    val name: String,
    val description: String,
    @SerialName("starts_on") val startsOn: Long,
    @SerialName("ends_on") val endsOn: Long,
    val progress: ProgressDto,
    val started: Int,
    val points: ProgressDto
) {
    @Serializable
    data class ProgressDto(val done: Int, val total: Int)

    fun toModel() = CycleSummary(
        id = id,
        teamId = teamId,
        number = number.toInt(),
        name = name,
        description = description,
        startsOn = startsOn,
        endsOn = endsOn,
        progress = Progress(progress.done, progress.total),
        started = started,
        points = Progress(points.done, points.total)
    )
}

@Serializable
internal data class CycleStartBody(val today: Long)

@Serializable
internal data class RolledOverAnswer(@SerialName("cycle_id") val cycleId: String, val name: String, val moved: Int) {
    fun toModel() = RolledOver(cycleId, name, moved)
}
