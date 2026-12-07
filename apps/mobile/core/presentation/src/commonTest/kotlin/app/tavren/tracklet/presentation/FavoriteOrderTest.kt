package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import kotlin.test.Test
import kotlin.test.assertEquals

class FavoriteOrderTest {
    private val a = Favorite(FavoriteKind.Project, "a", "A")
    private val b = Favorite(FavoriteKind.View, "b", "B")
    private val c = Favorite(FavoriteKind.Issue, "c", "C")

    @Test
    fun followsTheKeptOrder() {
        val order = listOf(favoriteKey(c), favoriteKey(a), favoriteKey(b))
        assertEquals(listOf(c, a, b), listOf(a, b, c).inOrder(order))
    }

    @Test
    fun aNewFavoriteComesLastAndAGoneOneIsIgnored() {
        val order = listOf("Team:gone", favoriteKey(b), favoriteKey(a))
        assertEquals(listOf(b, a, c), listOf(a, b, c).inOrder(order))
    }

    @Test
    fun withoutAnOrderTheyStayAsTheyCame() {
        assertEquals(listOf(a, b, c), listOf(a, b, c).inOrder(emptyList()))
    }

    @Test
    fun movesOneAndTheOthersMakeWay() {
        assertEquals(listOf("b", "c", "a"), listOf("a", "b", "c").moving(0, 2))
        assertEquals(listOf("c", "a", "b"), listOf("a", "b", "c").moving(2, 0))
    }

    @Test
    fun aMoveOutsideOrToItsOwnPlaceChangesNothing() {
        val keys = listOf("a", "b", "c")
        assertEquals(keys, keys.moving(1, 1))
        assertEquals(keys, keys.moving(0, 5))
        assertEquals(keys, keys.moving(-1, 1))
    }
}
