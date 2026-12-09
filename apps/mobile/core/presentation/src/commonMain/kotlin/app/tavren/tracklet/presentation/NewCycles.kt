package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.CycleSummary

private const val WEEK = 7L

/** Where a team's next cycle would start: after its last one, and not before today. */
fun nextCycleStart(cycles: List<CycleSummary>, teamId: String, today: Long): Long =
    maxOf(today, cycles.filter { it.teamId == teamId }.maxOfOrNull { it.endsOn + 1 } ?: today)

fun nextCycleNumber(cycles: List<CycleSummary>, teamId: String): Int =
    (cycles.filter { it.teamId == teamId }.maxOfOrNull { it.number } ?: 0) + 1

/** The last day of a cycle of `weeks` weeks. */
fun cycleEnd(startsOn: Long, weeks: Int): Long = startsOn + WEEK * weeks - 1

/** The team's cycle these days would run into, if there is one. */
fun overlappedCycle(cycles: List<CycleSummary>, teamId: String, startsOn: Long, endsOn: Long): CycleSummary? =
    cycles.firstOrNull { it.teamId == teamId && it.startsOn <= endsOn && startsOn <= it.endsOn }
