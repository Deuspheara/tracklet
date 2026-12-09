package app.tavren.tracklet.network

import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.TileEdit
import app.tavren.tracklet.model.TileKind
import app.tavren.tracklet.model.TileScope
import kotlin.test.Test
import kotlin.test.assertEquals

class TileEditTest {
    private val tiles = """[{"kind":"columns","slice":"labels","new":1},{"kind":"number"}]"""

    @Test
    fun aChangeKeepsWhatItDoesNotKnow() {
        assertEquals(
            """[{"kind":"trend","slice":"labels","new":1},{"kind":"number"}]""",
            editTiles(tiles, TileEdit.Kind(0, TileKind.Trend))
        )
        assertEquals(
            """[{"kind":"columns","slice":"labels","new":1},{"kind":"number","scope":{"team":"t"}}]""",
            editTiles(tiles, TileEdit.Scope(1, TileScope.Team("t")))
        )
        assertEquals(
            """[{"kind":"columns","slice":"labels","new":1},{"kind":"number","segment":null}]""",
            editTiles(tiles, TileEdit.Segment(1, Grouping.None))
        )
    }

    @Test
    fun chartsAreMovedCopiedAndRemoved() {
        val first = """{"kind":"columns","slice":"labels","new":1}"""
        val second = """{"kind":"number"}"""

        assertEquals("[$second,$first]", editTiles(tiles, TileEdit.Move(1, -1)))
        assertEquals("[$first,$second]", editTiles(tiles, TileEdit.Move(0, -1)))
        assertEquals("[$first,$first,$second]", editTiles(tiles, TileEdit.Duplicate(0)))
        assertEquals("[$second]", editTiles(tiles, TileEdit.Remove(0)))
        assertEquals("[$first,$second]", editTiles(tiles, TileEdit.Remove(5)))
    }
}
