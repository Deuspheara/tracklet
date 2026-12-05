/**
 * The cursor and the multi-selection of a list of issues, as the desktop app keeps them
 * (`crates/desktop/src/screens/team_list/select.rs`): the checkbox and modifier clicks, ranges from
 * an anchor, Shift with the arrows, and select all, over exactly the issues the list shows.
 * Values: each change gives a new selection, for a view model's state.
 */
package app.tavren.tracklet.presentation.selection

/** The ids from `a` to `b`, both included, either way round, in `order`; just `b` when `a` is not listed. */
fun rangeOf(order: List<String>, a: String, b: String): List<String> {
    val i = order.indexOf(a)
    val j = order.indexOf(b)
    return when {
        i >= 0 && j >= 0 -> order.subList(minOf(i, j), maxOf(i, j) + 1).toList()
        j >= 0 -> listOf(b)
        else -> emptyList()
    }
}

/** The id `delta` rows from `current` in `order`, held at the ends; the first row when `current` is not listed. */
fun moveCursor(order: List<String>, current: String?, delta: Int): String? {
    val at = current?.let { order.indexOf(it) } ?: -1
    if (at < 0) return order.firstOrNull()
    return order[(at + delta).coerceIn(0, order.lastIndex)]
}

/**
 * The selected issues. `anchor` is where the next range starts; `base` is what was selected
 * before the range being drawn, which a new range keeps.
 */
data class ListSelection(
    val selected: Set<String> = emptySet(),
    val anchor: String? = null,
    val base: Set<String> = emptySet()
) {
    val isEmpty: Boolean get() = selected.isEmpty()

    /** Add or remove one issue; it anchors the next range. */
    fun toggle(id: String): ListSelection {
        val now = if (id in selected) selected - id else selected + id
        return ListSelection(now, id, now)
    }

    /** Everything from the anchor to `id`, in place of the range drawn before. */
    fun rangeTo(id: String, order: List<String>): ListSelection {
        val from = anchor?.takeIf { it in order }
            ?: return copy(anchor = id, base = selected).rangeFrom(id, id, order)
        return rangeFrom(from, id, order)
    }

    /**
     * A click on `id`: Shift draws a range, the main modifier (Command or Control) toggles.
     * A plain click selects nothing and only moves the anchor; [ClickResult.selecting] says which.
     */
    fun click(id: String, shift: Boolean, primary: Boolean, order: List<String>): ClickResult = when {
        shift -> ClickResult(rangeTo(id, order), true)
        primary -> ClickResult(toggle(id), true)
        else -> ClickResult(copy(anchor = id, base = selected), false)
    }

    /**
     * Shift with an arrow: the cursor moves `delta` rows from `cursor` and the range from the
     * anchor follows it. Gives the selection and where the cursor is now.
     */
    fun extend(cursor: String?, delta: Int, order: List<String>): Extended {
        val here = cursor?.takeIf { it in order }
        var start = this
        if (anchor == null || anchor !in selected) start = start.copy(anchor = here, base = selected)
        val next = if (here == null) {
            moveCursor(order, null, delta)
        } else {
            order.getOrNull((order.indexOf(here) + delta).coerceAtLeast(0)) ?: here
        } ?: return Extended(this, cursor)
        if (start.anchor == null) start = start.copy(anchor = next)
        return Extended(start.rangeTo(next, order), next)
    }

    /** Every issue the list shows. */
    fun selectAll(order: List<String>): ListSelection = ListSelection(order.toSet())

    /** Nothing selected, as Escape leaves it. */
    fun cleared(): ListSelection = ListSelection()

    /** Without the issues the list no longer shows, after a filter or a change elsewhere. */
    fun within(order: List<String>): ListSelection {
        val shown = order.toSet()
        return ListSelection(selected intersect shown, anchor?.takeIf { it in shown }, base intersect shown)
    }

    /** What an action reaches: the selection when `id` is in it, else `id` alone, as the desktop's menus do. */
    fun targets(id: String, order: List<String>): List<String> =
        if (id in selected) order.filter { it in selected } else listOf(id)

    private fun rangeFrom(from: String, to: String, order: List<String>): ListSelection =
        copy(selected = base + rangeOf(order, from, to), anchor = from)
}

data class ClickResult(val selection: ListSelection, val selecting: Boolean)

data class Extended(val selection: ListSelection, val cursor: String?)
