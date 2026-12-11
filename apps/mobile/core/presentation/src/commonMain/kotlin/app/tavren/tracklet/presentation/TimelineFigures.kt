package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.ProjectInfo
import kotlin.math.roundToLong
import kotlinx.datetime.LocalDate

/** How much of the calendar the timeline shows: `pxPerDay` is in dp. */
enum class TimelineZoom(val pxPerDay: Float, val tickDays: Int) {
    Week(36f, 1),
    Month(15f, 7),
    Quarter(6f, 7),
    Year(2.5f, 14);

    val label: String
        get() = when (this) {
            Week -> SharedWords.timelineWeek
            Month -> SharedWords.timelineMonth
            Quarter -> SharedWords.timelineQuarter
            Year -> SharedWords.timelineYear
        }

    /** Quarter and year snap a bar to whole weeks, closer zooms to whole days. */
    val snapsToWeeks: Boolean get() = this == Quarter || this == Year
}

/** What dragging a bar changes. */
enum class DragMode { Move, ResizeStart, ResizeEnd }

/** `days` rounded to the grid: whole days, or whole weeks when `weeks` is set. */
fun snapDays(days: Float, weeks: Boolean): Long = if (weeks) (days / 7f).roundToLong() * 7L else days.roundToLong()

/** The dates after a drag of `days` (already snapped); a bar always spans at least one day. */
fun draggedDates(mode: DragMode, start: Long, target: Long, days: Long): Pair<Long, Long> = when (mode) {
    DragMode.Move -> (start + days) to (target + days)
    DragMode.ResizeStart -> minOf(start + days, target - 1) to target
    DragMode.ResizeEnd -> start to maxOf(target + days, start + 1)
}

/** The projects with both dates, the earliest first, and those without. */
data class TimelineRows(val dated: List<ProjectInfo>, val undated: List<ProjectInfo>) {
    /** The first and last day the bars need. */
    fun span(today: Long): LongRange {
        val first = dated.minOfOrNull { it.startOn ?: today } ?: today
        val last = dated.maxOfOrNull { it.targetOn ?: today } ?: today
        return (minOf(first, today) - LEAD)..(maxOf(last, today) + TAIL)
    }

    private companion object {
        const val LEAD = 30L
        const val TAIL = 90L
    }
}

fun timelineRows(projects: List<ProjectInfo>): TimelineRows {
    val (dated, undated) = projects.partition { it.startOn != null && it.targetOn != null }
    return TimelineRows(
        dated.sortedWith(compareBy({ it.startOn }, { it.name.lowercase() })),
        undated.sortedBy { it.name.lowercase() }
    )
}

/** The first day of a month, with its name; `year` is set on January. */
data class MonthMark(val day: Long, val name: String, val year: Int?)

/** The firsts of the months that fall in `days`. */
fun monthMarks(days: LongRange): List<MonthMark> {
    val names = SharedWords.timeMonths.split(",").map { it.uppercase() }
    return days.mapNotNull { day ->
        val date = LocalDate.fromEpochDays(day)
        if (date.day != 1) {
            null
        } else {
            MonthMark(day, names[date.month.ordinal], date.year.takeIf { date.month.ordinal == 0 })
        }
    }
}

/** How long a project runs, in words: "6 weeks", "3 days". */
fun ProjectInfo.duration(): String {
    val days = (targetOn ?: return "") - (startOn ?: return "") + 1
    return when {
        days >= 14 && days % 7 == 0L -> SharedWords.cyclesWeeks((days / 7).toInt())
        days >= 60 -> SharedWords.timelineMonths((days / 30).toInt())
        else -> SharedWords.timelineDays(days.toInt())
    }
}
