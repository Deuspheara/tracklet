package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.CycleSummary
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.ProgressDay
import app.tavren.tracklet.model.TrendUnit

/** Where a cycle stands in time. */
enum class CyclePhase {
    Current,
    Upcoming,
    Past;

    val title: String
        get() = when (this) {
            Current -> SharedWords.cyclesCurrent
            Upcoming -> SharedWords.cyclesUpcoming
            Past -> SharedWords.cyclesPast
        }
}

fun CycleSummary.phase(today: Long): CyclePhase = when {
    today < startsOn -> CyclePhase.Upcoming
    today > endsOn -> CyclePhase.Past
    else -> CyclePhase.Current
}

/** The cycles of one phase: the running ones, the next first, the past the latest first. */
data class CycleSection(val phase: CyclePhase, val cycles: List<CycleSummary>)

fun cycleSections(cycles: List<CycleSummary>, today: Long): List<CycleSection> {
    val by = cycles.groupBy { it.phase(today) }
    return listOfNotNull(
        by[CyclePhase.Current]?.sortedBy { it.startsOn },
        by[CyclePhase.Upcoming]?.sortedBy { it.startsOn },
        by[CyclePhase.Past]?.sortedByDescending { it.startsOn }
    ).map { CycleSection(it.first().phase(today), it) }
}

/** "Day 8 of 14" while it runs, "Starts in 3 days" before, "Ended" after. */
fun CycleSummary.timing(today: Long): String = when (phase(today)) {
    CyclePhase.Current -> SharedWords.cyclesDay(day = today - startsOn + 1, length = endsOn - startsOn + 1)
    CyclePhase.Upcoming -> SharedWords.cyclesStartsIn((startsOn - today).toInt())
    CyclePhase.Past -> SharedWords.cyclesEnded
}

/** The days left in a running cycle, today included; none otherwise. */
fun CycleSummary.daysLeft(today: Long): Long = if (phase(today) == CyclePhase.Current) endsOn - today + 1 else 0

/** The share of the cycle's issues that are done, in whole percent. */
fun CycleSummary.percentDone(): Int = if (progress.total == 0) 0 else progress.done * 100 / progress.total

/** A cycle's scope and finished issues, a day at a time from its first day to its last. */
data class ScopeSeries(
    /** The issues in the cycle, each day. */
    val scope: List<Int>,
    /** The issues finished, each day up to today. */
    val completed: List<Int>,
    /** The index of today in the series, or null before and after the cycle. */
    val today: Int?,
    /** The issues started or finished, each day up to today; empty where it is not known. */
    val started: List<Int> = emptyList()
)

/**
 * The scope chart of `cycle` from the server's account of each day. Null when it has no day of the
 * cycle yet. The days after the last one keep its scope.
 */
fun progressSeries(cycle: CycleSummary, days: List<ProgressDay>, today: Long): ScopeSeries? {
    val within = days.filter { it.day in cycle.startsOn..cycle.endsOn }
    if (within.isEmpty()) return null
    val length = (cycle.endsOn - cycle.startsOn + 1).toInt().coerceAtLeast(2)
    val byDay = within.associateBy { (it.day - cycle.startsOn).toInt() }
    val known = byDay.keys.max()
    // A cycle too long to be answered whole starts at the first day there is.
    var last = within.first()
    val all = List(length) { index -> (byDay[index] ?: last).also { last = it } }
    return ScopeSeries(
        scope = all.map { it.scope },
        completed = all.take(known + 1).map { it.completed },
        today = (today - cycle.startsOn).toInt().takeIf { today in cycle.startsOn..cycle.endsOn },
        started = all.take(known + 1).map { it.started }
    )
}

/**
 * The scope chart of `cycle` from what the server knows of its issues: how many were made and how
 * many were finished in each period. The server keeps no history of when an issue joined a cycle,
 * so an issue enters the scope on the day it was made (or at the first day, if before), which only
 * differs for issues added to the cycle after they were made.
 */
fun scopeSeries(cycle: CycleSummary, trend: List<InsightPeriod>, unit: TrendUnit, today: Long): ScopeSeries {
    val days = (cycle.endsOn - cycle.startsOn + 1).toInt().coerceAtLeast(2)
    val last = (today - cycle.startsOn).coerceIn(0, days - 1L).toInt()
    val made = IntArray(days)
    val finished = IntArray(days)
    val length = when (unit) {
        TrendUnit.Day -> 1L
        TrendUnit.Week -> 7L
        TrendUnit.Month -> 30L
    }
    trend.forEach { period ->
        // A period counts on its last day, or today if it is still going on.
        val end = minOf(period.start + length - 1, today)
        val at = (end - cycle.startsOn).coerceIn(0, days - 1L).toInt()
        made[at] += period.created
        finished[at] += period.completed
    }
    val total = cycle.progress.total
    var scope = 0
    var done = 0
    val scopes = IntArray(days) { index ->
        scope += made[index]
        scope
    }
    val dones = IntArray(days) { index ->
        done += finished[index]
        done
    }
    // Issues made before the window the server looked at are in the scope from the first day.
    val missing = (total - scopes[days - 1]).coerceAtLeast(0)
    return ScopeSeries(
        scope = scopes.map { (it + missing).coerceAtLeast(0) },
        completed = (0..last).map { minOf(dones[it], total) },
        today = last.takeIf { today in cycle.startsOn..cycle.endsOn }
    )
}
