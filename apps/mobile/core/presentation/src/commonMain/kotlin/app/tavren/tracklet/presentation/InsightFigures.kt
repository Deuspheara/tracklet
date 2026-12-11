package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.InsightBar
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.InsightPeriod
import app.tavren.tracklet.model.TrendUnit
import kotlin.math.roundToLong

/** A figure as the panel writes it: whole where it is whole, one decimal otherwise, with its unit. */
fun figure(value: Double, measure: InsightMeasure): String {
    val tenths = (value * 10).roundToLong()
    val number = if (tenths % 10 == 0L) "${tenths / 10}" else "${tenths / 10}.${tenths % 10}"
    return when (measure) {
        InsightMeasure.Count -> number
        InsightMeasure.Estimate -> "$number ${SharedWords.insightsPoints}"
        InsightMeasure.LeadTime, InsightMeasure.CycleTime -> "$number ${SharedWords.insightsDays}"
    }
}

/** What a share of the issues is, in whole percent; nothing when there are none. */
fun share(part: Int, whole: Int): String = if (whole <= 0) "" else "${(part * 100.0 / whole).roundToLong()}%"

/** How a period is named on the trend's axis: the day it starts, "Mar 4"; a month alone for a month. */
fun periodName(period: InsightPeriod, unit: TrendUnit): String {
    val (_, month, day) = civil(period.start)
    val name = SharedWords.timeMonths.split(",")[month - 1]
    return if (unit == TrendUnit.Month) name else SharedWords.timeDay(name, day)
}

/** The bars' widths: each bar's value over the greatest, so that the greatest is whole. */
fun barFractions(bars: List<InsightBar>): List<Float> {
    val most = bars.maxOfOrNull { it.value } ?: return emptyList()
    return bars.map { if (most <= 0.0) 0f else (it.value / most).toFloat() }
}

/** The year, month (1 to 12) and day of the month of a day counted from 1970-01-01. */
internal fun civil(days: Long): Triple<Int, Int, Int> {
    // Howard Hinnant's days-to-civil, in the proleptic Gregorian calendar.
    val z = days + 719_468
    val era = (if (z >= 0) z else z - 146_096) / 146_097
    val dayOfEra = z - era * 146_097
    val yearOfEra = (dayOfEra - dayOfEra / 1_460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
    val dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
    val shifted = (5 * dayOfYear + 2) / 153
    val day = (dayOfYear - (153 * shifted + 2) / 5 + 1).toInt()
    val month = (if (shifted < 10) shifted + 3 else shifted - 9).toInt()
    val year = (yearOfEra + era * 400 + if (month <= 2) 1 else 0).toInt()
    return Triple(year, month, day)
}
