package app.tavren.tracklet.network

import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

/** TRK-250: the dashboards as the records route gives them. */
class WireDashboardsTest {
    private fun row(id: String, name: String, tiles: String): JsonObject = buildJsonObject {
        put("id", JsonPrimitive(id))
        put("name", JsonPrimitive(name))
        put("creator_id", JsonPrimitive("me"))
        put("tiles", JsonPrimitive(tiles))
    }

    @Test
    fun theUsualChartsAreRead() {
        val dashboard = RecordsAnswer(listOf(row("d", "Health", DEFAULT_TILES))).toDashboards().single()
        assertEquals(4, dashboard.tiles.size)
        assertEquals(TileKind.Trend, dashboard.tiles[1].kind)
        assertEquals(Grouping.Assignee, dashboard.tiles[2].slice)
        assertEquals(Grouping.Status, dashboard.tiles[2].segment)
        assertEquals(TileScope.All, dashboard.tiles[0].scope)
    }

    @Test
    fun aScopeNamesAKindAndItsId() {
        val tiles = """[{"kind":"number","scope":{"project":"p"},""" +
            """"measure":"lead_time","slice":"status","segment":null}]"""
        val tile = RecordsAnswer(listOf(row("d", "P", tiles))).toDashboards().single().tiles.single()
        assertEquals(TileScope.Project("p"), tile.scope)
        assertEquals(InsightMeasure.LeadTime, tile.measure)
    }

    @Test
    fun aLabelSliceIsKeptWithoutOne() {
        val tiles = """[{"kind":"columns","scope":"all","measure":"count","slice":"label","segment":null}]"""
        assertEquals(null, RecordsAnswer(listOf(row("d", "L", tiles))).toDashboards().single().tiles.single().slice)
    }

    @Test
    fun anUnreadableChartIsLeftOutAndTheRestStays() {
        val tiles = """[{"kind":"pie","scope":"all","measure":"count","slice":"status"},""" +
            """{"kind":"columns","scope":"all","measure":"count","slice":"status","segment":null}]"""
        assertEquals(1, RecordsAnswer(listOf(row("d", "Odd", tiles))).toDashboards().single().tiles.size)
    }

    @Test
    fun brokenTilesGiveAnEmptyDashboardAndTheListIsByName() {
        val all = RecordsAnswer(listOf(row("b", "beta", "not json"), row("a", "Alpha", "[]"))).toDashboards()
        assertEquals(listOf("Alpha", "beta"), all.map { it.name })
        assertEquals(0, all[1].tiles.size)
    }
}
