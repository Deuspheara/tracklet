package app.tavren.tracklet.model

/** What the figures count of the issues. */
enum class InsightMeasure(
    /** How the server names it. */
    val wire: String,
    val label: String,
    /** What a figure is of, after its number; empty for a plain count. */
    val unit: String
) {
    Count("count", "Issues", ""),
    Estimate("estimate", "Estimate", "pts"),
    LeadTime("lead_time", "Lead time", "d"),
    CycleTime("cycle_time", "Cycle time", "d");

    /** Whether a figure is a median of days, which cannot be split in parts that add up. */
    val duration: Boolean get() = this == LeadTime || this == CycleTime
}

/** The groupings that figures can be split by. */
val INSIGHT_SPLITS: List<Grouping> =
    listOf(Grouping.Status, Grouping.Priority, Grouping.Assignee, Grouping.Project, Grouping.Cycle, Grouping.Team)

/** How long one point of a trend lasts. */
enum class TrendUnit { Day, Week, Month }

/** One bar: what a heading of the split holds, and what of it each segment holds. */
data class InsightBar(
    val key: String,
    val name: String,
    val value: Double,
    val issues: Int,
    val parts: List<InsightPart>
)

data class InsightPart(val key: String, val value: Double, val issues: Int)

data class InsightSegment(val key: String, val name: String)

/** The issues made and the issues completed in the period starting on `start`. */
data class InsightPeriod(val start: Long, val created: Int, val completed: Int)

/** The server's figures about the issues of a list. */
data class Insights(
    val issues: Int,
    val value: Double,
    val bars: List<InsightBar>,
    val segments: List<InsightSegment>,
    val unit: TrendUnit,
    /** Oldest first. */
    val trend: List<InsightPeriod>
)
