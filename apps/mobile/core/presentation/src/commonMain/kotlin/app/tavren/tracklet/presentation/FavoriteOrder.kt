/** The order a person puts their favorites in, kept on the device as the desktop keeps it. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Favorite

/** What tells a favorite from the others: what it names, not its name. */
fun favoriteKey(favorite: Favorite): String = "${favorite.kind.name}:${favorite.id}"

/**
 * `favorites` in the order of `order` (their keys); those it does not name, such as one just
 * starred, follow in the order they came, and keys of favorites that are gone are ignored.
 */
fun List<Favorite>.inOrder(order: List<String>): List<Favorite> {
    val place = order.withIndex().associate { (index, key) -> key to index }
    return sortedBy { place[favoriteKey(it)] ?: Int.MAX_VALUE }
}

/** `keys` with the one at `from` put where `to` is, the others making way; unchanged when either is outside. */
fun List<String>.moving(from: Int, to: Int): List<String> {
    if (from !in indices || to !in indices || from == to) return this
    val moved = toMutableList()
    moved.add(to, moved.removeAt(from))
    return moved
}
