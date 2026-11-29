/** What a person keeps at hand, as the server's `favorite` rows. */
package app.tavren.tracklet.network

import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Shortcuts
import kotlinx.serialization.json.JsonObject

/** The server's number of each kind (`FAVORITE_*`). It has kinds the phone shows no page of. */
internal val FavoriteKind.number: Long
    get() = when (this) {
        FavoriteKind.View -> 0
        FavoriteKind.Project -> 1
        FavoriteKind.Issue -> 4
        FavoriteKind.Team -> 5
    }

/** The row that names the project the bar shows: it stars nothing. */
internal const val BAR_ROW = 6L

/** In the order they were added. */
internal fun RecordsAnswer.toShortcuts(): Shortcuts = Shortcuts(
    favorites = rows
        .sortedWith(compareBy<JsonObject> { it.number("created_at") ?: 0 }.thenBy { it.words("id").orEmpty() })
        .mapNotNull { row ->
            val kind = FavoriteKind.entries.firstOrNull { it.number == row.number("kind") }
            val target = row.words("target_id")
            if (kind == null || target == null) null else Favorite(kind, target, row.words("label").orEmpty())
        },
    bar = rows.firstOrNull { it.number("kind") == BAR_ROW }?.words("target_id")
)

/** The id of the row that stars `target`, or with no target the bar's. */
internal fun RecordsAnswer.rowOf(target: String?): String? = rows.firstOrNull { row ->
    val bar = row.number("kind") == BAR_ROW
    if (target == null) bar else !bar && row.words("target_id") == target
}?.words("id")
