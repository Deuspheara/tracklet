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
    val segment: Grouping?
)

/** A page of charts. Tiles a newer server wrote that this build cannot read are left out. */
data class Dashboard(val id: String, val name: String, val creatorId: String, val tiles: List<DashTile>)
