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

/** The whole weeks a cycle lasts, at least one. */
fun cycleWeeks(cycle: CycleSummary): Int = maxOf(1, ((cycle.endsOn - cycle.startsOn + 1 + WEEK / 2) / WEEK).toInt())

/** The last day after an edit: it stays unless the start or the number of weeks changed. */
fun editedCycleEnd(was: CycleSummary, startsOn: Long, weeks: Int): Long =
    if (startsOn == was.startsOn && weeks == cycleWeeks(was)) was.endsOn else cycleEnd(startsOn, weeks)

/** The team's cycle these days would run into, if there is one; the one being changed aside. */
fun overlappedCycle(
    cycles: List<CycleSummary>,
    teamId: String,
    startsOn: Long,
    endsOn: Long,
    except: String? = null
): CycleSummary? =
    cycles.firstOrNull { it.id != except && it.teamId == teamId && it.startsOn <= endsOn && startsOn <= it.endsOn }
