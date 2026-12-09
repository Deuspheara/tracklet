package app.tavren.tracklet.network

import app.tavren.tracklet.model.ProgressDay
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
internal data class ProgressAnswer(
    @SerialName("starts_on") val startsOn: Long,
    @SerialName("ends_on") val endsOn: Long,
    val days: List<ProgressDayDto>
)

@Serializable
internal data class ProgressDayDto(val day: Long, val scope: Int, val started: Int, val completed: Int)

internal fun ProgressAnswer.toModel(): List<ProgressDay> =
    days.map { ProgressDay(it.day, it.scope, it.started, it.completed) }
