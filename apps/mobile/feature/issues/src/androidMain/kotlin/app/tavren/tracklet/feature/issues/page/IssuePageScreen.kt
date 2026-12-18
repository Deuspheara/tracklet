package app.tavren.tracklet.feature.issues.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.ActionMenu
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.DesktopHeader
import app.tavren.tracklet.designsystem.LinkPreviews
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalPropertiesRail
import app.tavren.tracklet.designsystem.LocalTextFiles
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.PageKeysEffect
import app.tavren.tracklet.designsystem.ReadingWidth
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.RichText
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.rememberCopy
import app.tavren.tracklet.feature.issues.R
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.generated.LayoutTokens
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** What the page can lead to. */
class IssuePageRoutes(
    val back: () -> Unit,
    /** Another issue, by its id. */
    val open: (id: String) -> Unit,
    val compose: () -> Unit
)

/** The page of the issue `name`, an id or an identifier. */
@Composable
fun IssuePageScreen(
    name: String,
    routes: IssuePageRoutes,
    model: IssuePageViewModel = koinViewModel { parametersOf(name) }
) {
    val state by model.state.collectAsStateWithLifecycle()
    val browser = LocalUriHandler.current
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    LaunchedEffect(model) {
        model.leads.collect { event ->
            when (event) {
                PageEvent.Leave -> routes.back()
                is PageEvent.Open -> routes.open(event.issueId)
                is PageEvent.Browse -> browser.openUri(event.address)
            }
        }
    }
    IssuePageContent(state, routes, model)
}

@Composable
internal fun IssuePageContent(state: IssuePageState, routes: IssuePageRoutes, actions: PageActions) {
    PageKeysEffect { command -> pageKey(command, state, routes, actions) }
    Box(Modifier.fillMaxSize()) {
        Screen {
            Header(state, routes, actions)
            val page = state.page
            val directory = state.directory
            if (page == null || directory == null) {
                val failure = state.failure
                state.opening?.takeIf { it.identifier.isNotEmpty() }?.let { OpeningHead(it) }
                Notice(
                    when {
                        state.loading -> SharedWords.pageLoading
                        else -> SharedWords.pageUnavailable
                    },
                    detail = failure?.message(),
                    loading = state.loading
                ) {
                    if (!state.loading) WordButton(SharedWords.listRetry, actions::refresh)
                }
                return@Screen
            }
            CompositionLocalProvider(LocalTextFiles provides page.attachments) {
                Column(
                    Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                ) {
                    Refreshable(state.refreshing, actions::refresh, Modifier.weight(1f).fillMaxWidth()) {
                        Body(state, page, routes, actions) {
                            if (page.issue.identifier.isNotEmpty() && !page.deleted) {
                                CommentBar(state.doing, directory, actions)
                            }
                        }
                    }
                }
            }
        }
        PageOverlay(state, actions, routes.open)
    }
}

/** On a laptop, `content` as wide as the reading column and in its middle; elsewhere as it is. */
@Composable
private fun ReadingColumn(modifier: Modifier, content: @Composable (Modifier) -> Unit) {
    if (LocalLook.current != Look.Desktop) return content(modifier)
    Box(modifier, contentAlignment = Alignment.TopCenter) {
        content(Modifier.widthIn(max = ReadingWidth).fillMaxSize())
    }
}

/** A laptop's head: where the issue is, then its link, its star and the rest. */
@Composable
private fun Breadcrumb(state: IssuePageState, routes: IssuePageRoutes, actions: PageActions) {
    val issue = state.page?.issue
    val team = issue?.let { state.directory?.team(it.teamId)?.name }
    val words = listOfNotNull(team, issue?.identifier?.ifEmpty { null }, issue?.title).joinToString("  ›  ")
    val entries = menu(state.page, state.directory, state.favorite, actions)
    DesktopHeader(words, routes.back, glyph = null) {
        entries.firstOrNull { it.label == SharedWords.pageCopyLink }?.let {
            DesktopButton(it.run, glyph = TrackletIcons.Link, name = it.label)
            DesktopButton(
                actions::toggleFavorite,
                glyph = TrackletIcons.Star,
                name = if (state.favorite) SharedWords.rowUnfavorite else SharedWords.pageFavorite,
                chosen = state.favorite
            )
        }
        var open by remember { mutableStateOf(false) }
        Box {
            DesktopButton({ open = true }, glyph = TrackletIcons.More, name = SharedWords.pageMoreOptions)
            ActionMenu(entries, open) { open = false }
        }
    }
}

@Composable
private fun Header(state: IssuePageState, routes: IssuePageRoutes, actions: PageActions) {
    if (LocalLook.current == Look.Desktop) return Breadcrumb(state, routes, actions)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = Space.sm),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        CircleButton(TrackletIcons.Back, SharedWords.navBack, routes.back)
        ScreenActions(
            primary = ScreenAction(SharedWords.navNewIssue, routes.compose, TrackletIcons.Compose),
            menu = menu(state.page, state.directory, state.favorite, actions)
        )
    }
}

/** What the page's menu offers: everything for an issue the server has, little for one it has not. */
@Composable
private fun menu(
    page: IssueDetail?,
    directory: Directory?,
    favorite: Boolean,
    actions: PageActions
): List<ScreenAction> {
    val copy = rememberCopy()
    val refresh = ScreenAction(SharedWords.pageRefresh, actions::refresh, TrackletIcons.Cycle, startsGroup = true)
    val issue = page?.issue?.takeIf { it.identifier.isNotEmpty() && !page.deleted } ?: return listOf(refresh)
    val keep = if (favorite) SharedWords.rowUnfavorite else SharedWords.pageFavorite
    val follow = if (page.subscribed) SharedWords.rowUnsubscribe else SharedWords.rowSubscribe
    val copyLink = {
        actions.webAddress()?.let {
            copy(it)
            actions.announce(SharedWords.pageLinkCopied)
        }
        Unit
    }
    val copyId = {
        copy(issue.identifier)
        actions.announce(SharedWords.pageIdCopied(issue.identifier))
    }
    val copyBranch = {
        actions.branchName()?.let {
            copy(it)
            actions.announce(SharedWords.saidCopied)
        }
        Unit
    }
    val delete = ScreenAction(SharedWords.pageDelete, actions::delete, TrackletIcons.Trash, destructive = true)
        .takeIf { directory?.mayDelete(issue.creatorId) != false }
    return listOfNotNull(
        ScreenAction(SharedWords.pageEditDescription, { actions.open(Overlay.Describe) }, TrackletIcons.Compose),
        ScreenAction(SharedWords.pageAttach, { actions.open(Overlay.Attach) }, TrackletIcons.Paperclip),
        ScreenAction(SharedWords.rowAddSubIssue, { actions.open(Overlay.SubIssue()) }, TrackletIcons.SubIssue),
        ScreenAction(SharedWords.pageAddRelation, { actions.open(Overlay.RelationKinds) }, TrackletIcons.Link),
        ScreenAction(SharedWords.rowRemind, { actions.open(Overlay.Remind) }, TrackletIcons.Bell),
        ScreenAction(follow, actions::toggleSubscription, TrackletIcons.Inbox, startsGroup = true),
        ScreenAction(keep, actions::toggleFavorite, TrackletIcons.Star),
        ScreenAction(SharedWords.pageCopyLink, copyLink, TrackletIcons.Link),
        ScreenAction(SharedWords.rowCopyId, copyId, TrackletIcons.Label),
        ScreenAction(SharedWords.rowCopyBranch, copyBranch, TrackletIcons.Code),
        ScreenAction(SharedWords.rowDuplicate, actions::duplicate, TrackletIcons.Plus, startsGroup = true),
        ScreenAction(SharedWords.rowArchive, actions::archive, TrackletIcons.Archive),
        delete
    ) + moderation(issue, directory, actions) + refresh
}

/** Reporting an issue someone else filed, and blocking them. */
@Composable
private fun moderation(issue: Issue, directory: Directory?, actions: PageActions): List<ScreenAction> {
    if (directory == null || !directory.mayReport(issue.creatorId)) return emptyList()
    val report = ScreenAction(
        stringResource(R.string.phone_report_issue),
        { actions.askReport(null, issue.creatorId) },
        TrackletIcons.Comment,
        startsGroup = true
    )
    val creator = directory.blockable(issue.creatorId) ?: return listOf(report)
    val block = ScreenAction(
        stringResource(R.string.phone_block_person, creator.name),
        { actions.askBlock(creator.id) },
        TrackletIcons.Person
    )
    return listOf(report, block)
}

@Composable
private fun Body(
    state: IssuePageState,
    page: IssueDetail,
    routes: IssuePageRoutes,
    actions: PageActions,
    comment: @Composable () -> Unit
) {
    val directory = state.directory ?: return
    val feed = feedOf(page)
    val properties = @Composable { Properties(page.issue, directory, state.looked.milestones, actions::open) }
    // On a window as wide as a desktop's, the properties stand in a rail beside the page.
    val rail = LocalPropertiesRail.current
    val column = @Composable { modifier: Modifier ->
        val top = if (LocalLook.current == Look.Desktop) Space.xxl else 0.dp
        LazyColumn(modifier, contentPadding = PaddingValues(top = top, bottom = Space.xl)) {
            sections(state, page, directory, feed, routes, actions, properties.takeUnless { rail })
        }
    }
    // The comment bar is under the column alone, so that the rail's edge runs to the foot.
    val main = @Composable { modifier: Modifier ->
        Column(modifier) {
            ReadingColumn(Modifier.weight(1f).fillMaxWidth()) { column(it) }
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                val desktop = LocalLook.current == Look.Desktop
                Box(if (desktop) Modifier.widthIn(max = ReadingWidth) else Modifier) { comment() }
            }
        }
    }
    if (!rail) {
        main(Modifier.fillMaxSize())
        return
    }
    Row(Modifier.fillMaxSize()) {
        main(Modifier.weight(1f).fillMaxHeight())
        VerticalDivider(color = Tracklet.colors.borderSubtle)
        Column(Modifier.width(LayoutTokens.RAIL_WIDTH.dp).fillMaxHeight().verticalScroll(rememberScrollState())) {
            Text(
                SharedWords.pageProperties,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary,
                modifier = Modifier.padding(start = Space.screen, top = Space.md).semantics { heading() }
            )
            properties()
        }
    }
}

private fun LazyListScope.sections(
    state: IssuePageState,
    page: IssueDetail,
    directory: Directory,
    feed: List<FeedItem>,
    routes: IssuePageRoutes,
    actions: PageActions,
    properties: (@Composable () -> Unit)?
) {
    if (page.deleted) item(key = "deleted") { Deleted(actions::restore) }
    item(key = "head") { Head(page, state.doing, routes.open, actions) }
    if (properties != null) item(key = "properties") { properties() }
    if (page.description.lines.isNotEmpty()) {
        item(key = "description") {
            Column(Modifier.padding(horizontal = Space.screen, vertical = Space.md)) {
                RichText(page.description.lines)
                LinkPreviews(page.description.lines, Modifier.padding(top = Space.sm))
            }
        }
    } else if (page.issue.identifier.isNotEmpty() && !page.deleted) {
        item(key = "description") {
            WordButton(SharedWords.pageAddDescription, { actions.open(Overlay.Describe) }, quiet = true)
        }
    }
    item(key = "reactions") {
        Reactions(
            page.reactions,
            onToggle = { actions.react(null, it) },
            onAdd = { actions.open(Overlay.Reaction(null)) },
            modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
        )
    }
    if (page.children.isNotEmpty()) {
        item(key = "children") {
            SubIssues(
                page,
                directory,
                routes.open,
                onMove = if (LocalLook.current == Look.Phone) null else actions::moveChild
            ) { actions.open(Overlay.SubIssue()) }
        }
    }
    if (page.relations.isNotEmpty()) {
        item(key = "relations") {
            Relations(page, directory, routes.open) { actions.open(Overlay.Relation(it)) }
        }
    }
    if (page.attachments.isNotEmpty() || page.codeLinks.isNotEmpty()) {
        item(key = "files") { Files(page, actions::openFile) }
    }
    if (page.branches.isNotEmpty()) {
        item(key = "branches") { Branches(page, directory) }
    }
    item(key = "activity") {
        HorizontalDivider(Modifier.padding(top = Space.md), color = Tracklet.colors.borderSubtle)
        Text(
            SharedWords.pageActivity,
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text,
            modifier = Modifier.padding(Space.screen).semantics { heading() }
        )
    }
    items(feed.size, key = { feed[it].key }) { index ->
        FeedEntry(feed[index], directory, joined = index < feed.lastIndex, actions)
    }
    state.failure?.let { failure ->
        item(key = "failure") {
            Text(
                failure.message(),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.danger,
                modifier = Modifier.padding(Space.screen)
            )
        }
    }
}

/** Says that the issue was deleted, and brings it back. */
@Composable
private fun Deleted(onRestore: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = Space.screen, end = Space.sm),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(SharedWords.pageDeleted, style = Tracklet.type.secondary, color = Tracklet.colors.danger)
        WordButton(SharedWords.pageRestore, onRestore)
    }
}

/** The property each picking key opens on the page. */
private val PICKED = mapOf(
    Command.PickStatus to IssueProperty.Status,
    Command.PickAssignee to IssueProperty.Assignee,
    Command.PickPriority to IssueProperty.Priority,
    Command.PickLabel to IssueProperty.Labels,
    Command.PickDue to IssueProperty.Due,
    Command.PickEstimate to IssueProperty.Estimate
)

/** An issue page's keys, the desktop's: a property, a relation, a sub-issue, or Escape to leave. */
internal fun pageKey(command: Command, state: IssuePageState, routes: IssuePageRoutes, actions: PageActions): Boolean {
    if (state.doing.overlay != null) return false
    val property = PICKED[command]
    val ready = state.page?.let { !it.deleted } == true
    return when {
        command == Command.CloseIssue -> true.also { routes.back() }
        !ready -> false
        property != null -> true.also { actions.open(Overlay.Property(property)) }
        command == Command.AddRelation -> true.also { actions.open(Overlay.RelationKinds) }
        command == Command.AddSubIssue -> true.also { actions.open(Overlay.SubIssue()) }
        command == Command.ToggleSubscribe -> true.also { actions.toggleSubscription() }
        else -> false
    }
}
