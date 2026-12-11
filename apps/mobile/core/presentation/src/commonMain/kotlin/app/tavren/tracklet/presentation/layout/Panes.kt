/**
 * What is open over a place of a wide window, and in which pane: a list of issues on the left,
 * an issue or a project beside it. Both apps keep the same rules (the iPad's `Router`, Android's
 * tab stacks), so that a window keeps what it showed as it narrows to one pane and widens again.
 */
package app.tavren.tracklet.presentation.layout

import app.tavren.tracklet.model.FavoriteKind

/** Where a screen stands: alone, as the list beside the detail, or as the detail. */
enum class Pane { Single, List, Detail }

/** A page open over a place's first screen. `kind` is null for a cycle, which cannot be a favorite. */
data class OpenPage(val kind: FavoriteKind?, val id: String) {
    /** A list of issues stands in the list's pane; an issue or a project is a detail. */
    val isList: Boolean get() = kind == FavoriteKind.Team || kind == FavoriteKind.View
}

/** The rules of the pages open over one place, the first opened first. */
object Panes {
    /**
     * `open` with `page` opened from a screen in `pane`. From the list, what was beside it goes
     * and the lists stay; from anywhere else the page goes over what is shown, once.
     */
    fun opening(open: List<OpenPage>, page: OpenPage, pane: Pane): List<OpenPage> = when {
        pane == Pane.List -> open.filter { it.isList } + page
        open.lastOrNull() == page -> open
        else -> open + page
    }

    /** `open` without `page` and what was opened over it, as going back from it does. */
    fun closing(open: List<OpenPage>, page: OpenPage): List<OpenPage> {
        val at = open.lastIndexOf(page)
        return if (at < 0) open else open.take(at)
    }

    /** The list in the list's pane, when it is not the place's own first screen. */
    fun list(open: List<OpenPage>): OpenPage? = open.lastOrNull { it.isList }

    /** The page in the detail's pane: the first detail opened; the others are over it. */
    fun detail(open: List<OpenPage>): OpenPage? = open.firstOrNull { !it.isList }

    /** What was opened over the detail, the topmost last. */
    fun overDetail(open: List<OpenPage>): List<OpenPage> {
        val first = open.indexOfFirst { !it.isList }
        return if (first < 0) emptyList() else open.drop(first + 1)
    }
}
