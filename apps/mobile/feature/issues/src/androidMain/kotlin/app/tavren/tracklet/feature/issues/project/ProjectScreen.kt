package app.tavren.tracklet.feature.issues.project

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.PageHeader
import app.tavren.tracklet.designsystem.ProjectMark
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rememberCopy
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.feature.issues.initiatives.UpdateForm
import app.tavren.tracklet.feature.issues.list.IssueListActions
import app.tavren.tracklet.feature.issues.list.IssueListBody
import app.tavren.tracklet.feature.issues.list.IssueListOverlay
import app.tavren.tracklet.feature.issues.list.IssueListState
import app.tavren.tracklet.feature.issues.list.IssueListViewModel
import app.tavren.tracklet.feature.issues.list.ListOverlay
import app.tavren.tracklet.feature.issues.list.ListRoutes
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.list.actions
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.model.Health
import app.tavren.tracklet.model.ProjectStatus
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** What the project's page can ask for. */
internal data class ProjectActions(
    val show: (ProjectTab) -> Unit = {},
    val refresh: () -> Unit = {},
    val favorite: () -> Unit = {},
    val pin: () -> Unit = {},
    val copyLink: () -> Unit = {},
    val compose: () -> Unit = {},
    val choosing: (Boolean) -> Unit = {},
    val icon: (String?) -> Unit = {},
    val color: (String) -> Unit = {},
    val writing: (Boolean) -> Unit = {},
    val post: (Health, String) -> Unit = { _, _ -> },
    val status: (ProjectStatus) -> Unit = {},
    val lead: (String?) -> Unit = {},
    val start: (Long?) -> Unit = {},
    val target: (Long?) -> Unit = {}
)

/** The issues tab of a project's page, once it is shown. */
internal data class ProjectIssues(val state: IssueListState, val actions: IssueListActions)

/** A project: how it stands, what was written about it, and its issues. */
@Composable
fun ProjectScreen(
    id: String,
    routes: ListRoutes,
    model: ProjectViewModel = koinViewModel(key = "project-$id") { parametersOf(id) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    val copy = rememberCopy()
    val linkCopied = stringResource(R.string.phone_project_linkCopied)
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    // The issues are asked for when their tab is first shown.
    val issues = if (state.tab == ProjectTab.Issues) {
        val list: IssueListViewModel =
            koinViewModel(key = "project-issues-$id") { parametersOf(ListSubject.Project(id)) }
        val listed by list.state.collectAsStateWithLifecycle()
        LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { list.shown() }
        ProjectIssues(listed, list.actions(routes.open, routes.compose))
    } else {
        null
    }
    ProjectContent(
        state,
        issues,
        routes.back,
        ProjectActions(
            show = model::show,
            refresh = {
                model.refresh()
                issues?.actions?.refresh?.invoke()
            },
            favorite = model::toggleFavorite,
            pin = model::togglePin,
            copyLink = {
                model.webAddress()?.let {
                    copy(it)
                    model.announce(linkCopied)
                }
            },
            compose = routes.compose,
            choosing = model::choosing,
            icon = model::icon,
            color = model::color,
            writing = model::writing,
            post = model::postUpdate,
            status = model::setStatus,
            lead = model::setLead,
            start = model::setStart,
            target = model::setTarget
        )
    )
}

@Composable
internal fun ProjectContent(state: ProjectState, issues: ProjectIssues?, back: (() -> Unit)?, actions: ProjectActions) {
    Box(Modifier.fillMaxSize()) {
        Screen {
            val tint = if (state.color.isEmpty()) Tracklet.colors.textSecondary else colorOf(state.color)
            PageHeader(
                state.name,
                back,
                TrackletIcons.Projects,
                tint,
                mark = { ProjectMark(state.icon.ifEmpty { Companions.icon(state.id) }, state.color, size = it) }
            ) {
                ScreenActions(
                    primary = ScreenAction(
                        stringResource(R.string.phone_project_newIssue),
                        actions.compose,
                        TrackletIcons.Compose
                    ),
                    menu = menu(state, issues, actions)
                )
            }
            CapsuleChoice(ProjectTab.entries.map { it to it.label() }, selected = state.tab, onSelect = actions.show)
            when (state.tab) {
                ProjectTab.Overview -> Overview(state, actions)
                ProjectTab.Updates -> Updates(state, actions)
                ProjectTab.Issues -> issues?.let { IssueListBody(it.state, it.actions) }
            }
        }
        issues?.let { IssueListOverlay(it.state, it.actions) }
        if (state.choosing) MarkPicker(state, actions)
        if (state.writing) {
            ModalCard(stringResource(R.string.phone_project_writeUpdate), {
                actions.writing(false)
            }, width = 520.dp, height = 380.dp) {
                UpdateForm(actions.post, posting = state.saving, failed = state.postFailure?.message())
            }
        }
    }
}

@Composable
private fun menu(state: ProjectState, issues: ProjectIssues?, actions: ProjectActions): List<ScreenAction> {
    val list = issues?.actions
    return listOfNotNull(
        list?.let {
            ScreenAction(stringResource(R.string.phone_project_display), {
                it.show(ListOverlay.Display)
            }, TrackletIcons.List)
        },
        list?.let {
            ScreenAction(stringResource(R.string.phone_project_filter), {
                it.show(ListOverlay.Filter)
            }, TrackletIcons.Filter)
        },
        ScreenAction(
            stringResource(R.string.phone_project_writeUpdate),
            { actions.writing(true) },
            TrackletIcons.Comment,
            startsGroup = true
        ).takeIf { state.project != null },
        ScreenAction(
            stringResource(if (state.pinned) R.string.phone_project_unpin else R.string.phone_project_pin),
            actions.pin,
            TrackletIcons.Pin,
            startsGroup = true
        ),
        ScreenAction(
            stringResource(if (state.favorite) R.string.phone_project_unfavorite else R.string.phone_project_favorite),
            actions.favorite,
            TrackletIcons.Star
        ),
        ScreenAction(stringResource(R.string.phone_project_changeMark), {
            actions.choosing(true)
        }, TrackletIcons.Projects),
        ScreenAction(stringResource(R.string.phone_project_copyLink), actions.copyLink, TrackletIcons.Link),
        ScreenAction(stringResource(R.string.phone_project_refresh), actions.refresh, TrackletIcons.Cycle)
    )
}

@Composable
private fun ProjectTab.label(): String = stringResource(
    when (this) {
        ProjectTab.Overview -> R.string.phone_project_overview
        ProjectTab.Updates -> R.string.phone_project_updates
        ProjectTab.Issues -> R.string.phone_project_issues
    }
)
