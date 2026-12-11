package app.tavren.tracklet.feature.issues.list

import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.SavedFilter
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.served
import app.tavren.tracklet.presentation.SharedWords

/** What a list of issues is of. */
sealed interface ListSubject {
    data object Mine : ListSubject

    data class Team(val id: String) : ListSubject

    data class Project(val id: String) : ListSubject

    data class Cycle(val id: String) : ListSubject

    /** A saved view. */
    data class View(val id: String) : ListSubject
}

/** The question behind a list as it is shown: what the person's choice is then applied to. */
internal data class ListSource(
    /** What the choice of how to see it is remembered under. */
    val name: String,
    val title: String,
    val asks: IssueQuery,
    /** How it is laid out until the person chooses otherwise. */
    val usual: ListChoice = ListChoice(),
    /** Which of the three lists, for one's own. */
    val mine: MyIssuesFilter = MyIssuesFilter.Assigned
) {
    /** The question as `choice` lays it out and narrows it; a saved view narrows itself. */
    fun asked(choice: ListChoice): IssueQuery = if (asks.saved == null) {
        asks.copy(view = choice.view.served(), filter = choice.filter)
    } else {
        asks.copy(view = choice.view.served())
    }
}

internal fun mine(which: MyIssuesFilter, me: String) = ListSource(
    name = "my-issues.${which.name}",
    title = SharedWords.navMyIssues,
    asks = IssueQuery.mine(which, me),
    mine = which
)

internal fun saved(view: SavedView) = ListSource(
    name = "view.${view.id}",
    title = view.name,
    asks = IssueQuery(team = view.teamId, saved = SavedFilter(view.id, view.filter)),
    usual = ListChoice(view = view.layout)
)
