package app.tavren.tracklet.model

/** What a tile draws. */
enum class TileKind(val label: String) { Columns("Columns"), Trend("Over time"), Number("Number") }

/** Which issues a tile counts. */
sealed interface TileScope {
    data object All : TileScope

    data class Team(val id: String) : TileScope

    data class Project(val id: String) : TileScope

    /** Those a saved view lists. */
    data class View(val id: String) : TileScope
}

/**
 * One chart of a dashboard. `slice` is null when it is split by something the apps cannot ask the
 * server for yet (labels): the tile is then shown but not drawn.
 */
data class DashTile(
    val kind: TileKind,
    val scope: TileScope,
    val measure: InsightMeasure,
    val slice: Grouping?,
    val segment: Grouping?,
    /** Where it is among the charts as the server keeps them, unreadable ones included. */
    val at: Int = 0
)

/** A change to the charts of a dashboard; `at` is a chart's place as [DashTile.at] has it. */
sealed interface TileEdit {
    data object Add : TileEdit

    data class Kind(val at: Int, val kind: TileKind) : TileEdit

    data class Scope(val at: Int, val scope: TileScope) : TileEdit

    data class Measure(val at: Int, val measure: InsightMeasure) : TileEdit

    data class Slice(val at: Int, val slice: Grouping) : TileEdit

    /** [Grouping.None] splits the columns by nothing. */
    data class Segment(val at: Int, val segment: Grouping) : TileEdit

    data class Duplicate(val at: Int) : TileEdit

    /** Swap it with the chart `by` places on: -1 is earlier, 1 later. */
    data class Move(val at: Int, val by: Int) : TileEdit

    data class Remove(val at: Int) : TileEdit
}

/** A page of charts. Tiles a newer server wrote that this build cannot read are left out. */
data class Dashboard(val id: String, val name: String, val creatorId: String, val tiles: List<DashTile>)
