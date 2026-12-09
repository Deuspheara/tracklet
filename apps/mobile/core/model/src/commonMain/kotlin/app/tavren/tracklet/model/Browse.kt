/** What is browsed beside issues: projects, saved views and what the person keeps at hand. */
package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

@Serializable
enum class ProjectStatus { Backlog, Planned, InProgress, Completed, Canceled }

@Serializable
enum class Health { OnTrack, AtRisk, OffTrack }

/** One project waiting for another to finish first. */
@Serializable
data class ProjectDependency(val projectId: String, val blockerId: String)

/** A project with how far along it is. Days are counted since 1970-01-01. */
@Serializable
data class ProjectInfo(
    val id: String,
    val name: String,
    val summary: String,
    val status: ProjectStatus,
    /** `#rrggbb`, or empty. */
    val color: String = "",
    val leadId: String? = null,
    val startOn: Long? = null,
    val targetOn: Long? = null,
    /** From the latest update, when there is one. */
    val health: Health? = null,
    val priority: Priority = Priority.None,
    val labelIds: List<String> = emptyList(),
    val teamIds: List<String> = emptyList(),
    /** Issues, canceled ones aside. */
    val issues: Int = 0,
    val done: Int = 0
)

/** What someone wrote about how a project goes. */
@Serializable
data class ProjectUpdate(val id: String, val authorId: String?, val health: Health, val body: String, val at: Long)

/** A list someone saved: the issues its filter holds, laid out as it says. */
@Serializable
data class SavedView(
    val id: String,
    val name: String,
    val ownerId: String,
    val teamId: String? = null,
    val shared: Boolean = false,
    /** The filter as the server stores and reads it. */
    val filter: String,
    /** How its list is laid out until the person chooses otherwise. */
    val layout: ListView = ListView()
)

/**
 * A view to keep: a new one when `id` is null, else the one named, changed. `layout` is how it
 * narrows and lays out its list; null leaves what the view has.
 */
data class ViewDraft(
    val id: String?,
    val name: String,
    val teamId: String?,
    val shared: Boolean,
    val layout: Pair<IssueFilter, ListView>? = null
)

/** Who sees a view: the person who made it, a team, or everyone. */
enum class ViewScope { Me, Team, Everyone }

/** Who sees `view`. */
fun SavedView.scope(): ViewScope = when {
    !shared -> ViewScope.Me
    teamId != null -> ViewScope.Team
    else -> ViewScope.Everyone
}

@Serializable
enum class FavoriteKind { Project, View, Team, Issue }

/** Something kept at hand. `name` is what it was called then, for when nothing newer is known. */
@Serializable
data class Favorite(val kind: FavoriteKind, val id: String, val name: String)

/**
 * What a person keeps at hand, the same on every device: favorites in the order they were added,
 * and the project the bar shows.
 */
@Serializable
data class Shortcuts(val favorites: List<Favorite> = emptyList(), val bar: String? = null) {
    /** With `favorite` among them, or no longer: it is told apart by what it names, not its name. */
    fun keeping(favorite: Favorite, kept: Boolean): Shortcuts {
        val others = favorites.filterNot { it.kind == favorite.kind && it.id == favorite.id }
        val had = others.size != favorites.size
        return when {
            !kept -> copy(favorites = others)
            had -> this
            else -> copy(favorites = favorites + favorite)
        }
    }
}
