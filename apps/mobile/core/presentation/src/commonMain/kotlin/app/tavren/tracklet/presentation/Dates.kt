/** Times as the other Tracklet apps show them. The server sends whole days and milliseconds. */
package app.tavren.tracklet.presentation

import kotlin.time.Clock
import kotlin.time.Instant
import kotlinx.datetime.DatePeriod
import kotlinx.datetime.DayOfWeek
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.LocalTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.daysUntil
import kotlinx.datetime.plus
import kotlinx.datetime.toInstant
import kotlinx.datetime.toLocalDateTime

private const val MINUTE = 60_000L
private const val HOUR = 60 * MINUTE
private const val DAY = 24 * HOUR

private fun monthName(month: Int): String = SharedWords.timeMonths.split(",")[month]

fun now(): Long = Clock.System.now().toEpochMilliseconds()

/** The time and the zone screens read, which a test holds still. */
class WallClock(val now: () -> Long = ::now, val zone: () -> TimeZone = { TimeZone.currentSystemDefault() }) {
    /** The day it is, counted since 1970-01-01. */
    fun today(): Long = today(now(), zone())
}

/** The day it is where the phone is, counted since 1970-01-01. */
fun today(at: Long = now(), zone: TimeZone = TimeZone.currentSystemDefault()): Long =
    Instant.fromEpochMilliseconds(at).toLocalDateTime(zone).date.toEpochDays()

/** "just now", "5min ago", "3h ago", "2d ago". */
fun ago(at: Long, now: Long = now()): String {
    val passed = (now - at).coerceAtLeast(0)
    return when {
        passed < MINUTE -> SharedWords.timeJustNow
        passed < HOUR -> SharedWords.timeMinutesAgo(passed / MINUTE)
        passed < DAY -> SharedWords.timeHoursAgo(passed / HOUR)
        else -> SharedWords.timeDaysAgo(passed / DAY)
    }
}

/** "May 14", with the year when it is not the current one. */
fun formatDay(day: Long, today: Long = today()): String {
    val date = LocalDate.fromEpochDays(day)
    val month = monthName(date.month.ordinal)
    return if (date.year == LocalDate.fromEpochDays(today).year) {
        SharedWords.timeDay(month, date.day)
    } else {
        SharedWords.timeDayYear(month, date.day, date.year)
    }
}

/** "May 14, 09:05", with the year when it is not the current one. */
fun formatMoment(at: Long, zone: TimeZone = TimeZone.currentSystemDefault(), today: Long = today()): String {
    val there = Instant.fromEpochMilliseconds(at).toLocalDateTime(zone)
    val clock = "${there.hour.toString().padStart(2, '0')}:${there.minute.toString().padStart(2, '0')}"
    return SharedWords.timeMoment(formatDay(there.date.toEpochDays(), today), clock)
}

/** When a reminder is usually wanted, as the web app offers it, in milliseconds. */
fun reminderChoices(at: Long = now()): List<Pair<String, Long>> = listOf(
    SharedWords.choiceInAnHour to at + HOUR,
    SharedWords.choiceTomorrow to at + DAY,
    SharedWords.choiceNextWeek to at + 7 * DAY,
    SharedWords.choiceInTwoWeeks to at + 14 * DAY,
    SharedWords.choiceInAMonth to at + 30 * DAY
)

/** When people usually want to be told again, as times in milliseconds. */
fun snoozeChoices(at: Long = now(), zone: TimeZone = TimeZone.currentSystemDefault()): List<Pair<String, Long>> {
    val date = Instant.fromEpochMilliseconds(at).toLocalDateTime(zone).date
    fun morning(days: Int): Long =
        LocalDateTime(date.plus(DatePeriod(days = days)), LocalTime(9, 0)).toInstant(zone).toEpochMilliseconds()
    return listOf(
        SharedWords.choiceInAnHour to at + HOUR,
        SharedWords.choiceTomorrowMorning to morning(1),
        SharedWords.choiceNextWeek to morning(7 - date.dayOfWeek.ordinal),
        SharedWords.choiceInAMonth to morning(date.daysUntil(date.plus(DatePeriod(months = 1))))
    )
}

/** The days people usually mean when they give an issue a due date, in order. */
fun dueChoices(today: Long = today()): List<Pair<String, Long>> {
    val date = LocalDate.fromEpochDays(today)
    // The Friday of this week, or of the next one once it is the weekend or Friday itself.
    val friday = (DayOfWeek.FRIDAY.ordinal - date.dayOfWeek.ordinal).let { if (it <= 0) it + 7 else it }
    val monday = 7 - date.dayOfWeek.ordinal
    return listOf(
        SharedWords.choiceToday to today,
        SharedWords.choiceTomorrow to today + 1,
        SharedWords.choiceEndOfWeek to today + friday,
        SharedWords.choiceNextWeek to today + monday,
        SharedWords.choiceInTwoWeeks to today + 14,
        SharedWords.choiceInAMonth to date.plus(DatePeriod(months = 1)).toEpochDays()
    )
}
