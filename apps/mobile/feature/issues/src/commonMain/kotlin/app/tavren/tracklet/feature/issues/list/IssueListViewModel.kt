package app.tavren.tracklet.feature.issues.list

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tavren.tracklet.data.Announcement
import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.IssueActions
import app.tavren.tracklet.data.IssueList
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ListChoice
import app.tavren.tracklet.model.ListLayout
import app.tavren.tracklet.model.MyIssuesFilter
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.model.ViewDraft
import app.tavren.tracklet.model.ViewScope
import app.tavren.tracklet.presentation.BoardColumn
import app.tavren.tracklet.presentation.CardMove
import app.tavren.tracklet.presentation.IssueProperty
import app.tavren.tracklet.presentation.IssueSection
import app.tavren.tracklet.presentation.Landing
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.asColumn
import app.tavren.tracklet.presentation.boardColumns
import app.tavren.tracklet.presentation.cardMoveByKey
import app.tavren.tracklet.presentation.commands.Command
import app.tavren.tracklet.presentation.issueSections
import app.tavren.tracklet.presentation.landing
import app.tavren.tracklet.presentation.mayAdopt
import app.tavren.tracklet.presentation.menu.IssueAction
import app.tavren.tracklet.presentation.menu.MenuFacts
import app.tavren.tracklet.presentation.menu.MenuItem
import app.tavren.tracklet.presentation.menu.branchName
import app.tavren.tracklet.presentation.menu.copyMenu
import app.tavren.tracklet.presentation.menu.issueMenu
import app.tavren.tracklet.presentation.moveOnBoard
import app.tavren.tracklet.presentation.said
import app.tavren.tracklet.presentation.selection.ListSelection
import app.tavren.tracklet.presentation.selection.moveCursor
import app.tavren.tracklet.presentation.undoing
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What lies over the list. */
sealed interface ListOverlay {
    /** How the list is laid out. */
    data object Display : ListOverlay

    /** What narrows it. */
    data object Filter : ListOverlay

    /** What can be done to one issue, or to all of `targets` with it. */
    data class Actions(val issueId: String, val targets: List<String> = listOf(issueId)) : ListOverlay

    /** Keeping this list as a view, or changing the view it is of. */
    data object SaveView : ListOverlay

    /** A quick look at one issue, as the desktop's Space shows it. */
    data class Peek(val issueId: String) : ListOverlay

    /** The choices of one property of one issue, set on all of `targets`. */
    data class Property(val issueId: String, val property: IssueProperty, val targets: List<String> = listOf(issueId)) :
        ListOverlay
}

/** What a key asked of a list that its screen does, beyond the list itself. */
sealed interface ListKey {
    /** Done, or nothing to do: the key is used. */
    data object Done : ListKey

    /** Not this list's: the key goes on. */
    data object Ignored : ListKey

    data class Open(val issueId: String) : ListKey

    data object Compose : ListKey

    /** The list of shortcuts. */
    data object Help : ListKey
}

/** The property each picking command opens. */
private val PICKED = mapOf(
    Command.PickStatus to IssueProperty.Status,
    Command.PickAssignee to IssueProperty.Assignee,
    Command.PickPriority to IssueProperty.Priority,
    Command.PickLabel to IssueProperty.Labels,
    Command.PickDue to IssueProperty.Due,
    Command.PickEstimate to IssueProperty.Estimate
)

/** How far the cursor goes across the columns of a board and down its column, for each key. */
private val BOARD_MOVES = mapOf(
    Command.ColumnLeft to (-1 to 0),
    Command.ColumnRight to (1 to 0),
    Command.SelectPrevious to (0 to -1),
    Command.SelectNext to (0 to 1)
)

/** How far a card goes across the columns of a board and down its column, for each key. */
private val CARD_MOVES = mapOf(
    Command.MoveCardLeft to (-1 to 0),
    Command.MoveCardRight to (1 to 0),
    Command.MoveCardUp to (0 to -1),
    Command.MoveCardDown to (0 to 1)
)

/** The keyboard's cursor and the selection, over the rows the list shows. */
private data class Picking(val cursor: String? = null, val selection: ListSelection = ListSelection())

data class IssueListState(
    /** What the list is called: a team's or a view's name, say. */
    val title: String = "",
    /** Which of the three lists, for one's own. */
    val filter: MyIssuesFilter = MyIssuesFilter.Assigned,
    val choice: ListChoice = ListChoice(),
    val sections: List<IssueSection> = emptyList(),
    /** Nothing is kept and nothing has arrived yet. */
    val loading: Boolean = true,
    /** The person pulled to ask again, and the answer is awaited. */
    val refreshing: Boolean = false,
    val loadingMore: Boolean = false,
    val hasMore: Boolean = false,
    val failure: Failure? = null,
    val overlay: ListOverlay? = null,
    /** The issue the overlay is about. */
    val acting: Issue? = null,
    val directory: Directory? = null,
    /** Whether the person narrows this list: a saved view narrows itself. */
    val narrows: Boolean = true,
    /** The view this list is of is no longer there. */
    val missing: Boolean = false,
    val favorite: Boolean = false,
    /** The saved view this list is of, if it is of one. */
    val savedView: SavedView? = null,
    /** The person made that view and may change it. */
    val canEditView: Boolean = false,
    /** The team this list is of, if it is a team's. */
    val team: String? = null,
    /** The row the keyboard is on, if it has been used. */
    val cursor: String? = null,
    val selection: ListSelection = ListSelection(),
    /** The columns of a board, empty ones included; empty unless the list is laid out as one. */
    val columns: List<BoardColumn> = emptyList(),
    /** What the list asks of the server: the figures of [InsightsViewModel] are about the same issues. */
    val asks: IssueQuery = IssueQuery(),
    /** Whether the figures lie beside the list, where the window is wide. */
    val insights: Boolean = false
) {
    /** The ids of the rows, in the order they are shown. */
    val order: List<String> by lazy { sections.flatMap { section -> section.rows.map { it.id } } }

    /**
     * Whether the row is one of the last [within], where the next page is asked for. Asked as each
     * row appears: the screens must not walk the whole list to know it.
     */
    fun nearEnd(id: String, within: Int): Boolean = (maxOf(order.size - within, 0) until order.size)
        .any { order[it] == id }
}

/** What is being asked of the server, and how it went. */
private data class Asking(
    val refreshing: Boolean = false,
    val loadingMore: Boolean = false,
    val failure: Failure? = null
)

/** One list, as the person chose to see it. */
private data class Chosen(val source: ListSource, val choice: ListChoice) {
    val query: IssueQuery get() = source.asked(choice)
}

/** A list as arranged for the screen; `listed` is null until there is a list to arrange. */
private class Arranged(
    val directory: Directory?,
    val listed: Pair<Chosen, IssueList>? = null,
    val sections: List<IssueSection> = emptyList(),
    val columns: List<BoardColumn> = emptyList()
)

/** What a list is read from. */
class ListSources(
    val issues: IssueRepository,
    val directory: DirectoryRepository,
    val session: SessionRepository,
    val browse: BrowseRepository,
    val actions: IssueActions,
    val announcements: Announcements
)

// One list screen's every action: they share its state, so they are one class.
@Suppress("TooManyFunctions")
class IssueListViewModel(private val subject: ListSubject, private val from: ListSources) : ViewModel() {
    private val me = (from.session.state.value as? SessionState.SignedIn)?.account?.id.orEmpty()
    private val which = MutableStateFlow(MyIssuesFilter.Assigned)
    private val asking = MutableStateFlow(Asking())
    private val overlay = MutableStateFlow<ListOverlay?>(null)
    private val picking = MutableStateFlow(Picking())
    private val insights = MutableStateFlow(false)
    private val names = from.directory.directory

    /** Null while there is no knowing what the list is of; `missing` says it never will be. */
    private val source: Flow<ListSource?> = when (subject) {
        ListSubject.Mine -> which.map { mine(it, me) }

        is ListSubject.Team -> names.map { directory ->
            val name = directory?.team(subject.id)?.name.orEmpty()
            ListSource("team.${subject.id}", name, IssueQuery(team = subject.id))
        }

        is ListSubject.Project -> names.map { directory ->
            val name = directory?.projects?.firstOrNull { it.id == subject.id }?.name.orEmpty()
            ListSource("project.${subject.id}", name, IssueQuery(project = subject.id))
        }

        is ListSubject.Cycle -> names.map { directory ->
            val name = directory?.cycle(subject.id)?.title.orEmpty()
            ListSource("cycle.${subject.id}", name, IssueQuery(cycle = subject.id))
        }

        is ListSubject.View -> from.browse.views.map { views ->
            views?.firstOrNull { it.id == subject.id }?.let(::saved)
        }
    }

    private val missing: Flow<Boolean> = if (subject is ListSubject.View) {
        from.browse.views.map { views -> views != null && views.none { it.id == subject.id } }
    } else {
        flowOf(false)
    }

    /** Null until the phone has said how the list was last seen. */
    @OptIn(ExperimentalCoroutinesApi::class)
    private val chosen = source
        .distinctUntilChanged()
        .flatMapLatest { source ->
            if (source == null) {
                flowOf(null)
            } else {
                from.issues.choice(source.name, source.usual).map { Chosen(source, it) }
            }
        }
        .distinctUntilChanged()
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    @OptIn(ExperimentalCoroutinesApi::class)
    private val listed = chosen.flatMapLatest { chosen ->
        if (chosen == null) flowOf(null) else from.issues.list(chosen.query).map { chosen to it }
    }

    private val kept: Flow<Boolean> = from.browse.favorites.map { all ->
        val own = favorite()
        own != null && all.any { it.kind == own.kind && it.id == own.id }
    }

    /**
     * The rows under their headings, built when the list or its names change and not each time
     * something is opened, picked or asked for over them: a long list takes a while to arrange.
     */
    private val arranged = combine(listed, names) { listed, directory ->
        if (listed == null) return@combine Arranged(directory)
        val (chosen, list) = listed
        val grouping = chosen.choice.view.grouping
        val sections = issueSections(list.issues, list.groups, directory, list.waiting, grouping)
        val columns = if (chosen.choice.view.layout == ListLayout.Board) {
            val own = (subject as? ListSubject.Team)?.id
            val teams = listOfNotNull(own).ifEmpty { list.issues.map { it.teamId }.distinct() }
            boardColumns(sections, grouping, directory, teams)
        } else {
            emptyList()
        }
        Arranged(directory, listed, sections, columns)
    }

    private val shownList = combine(arranged, asking, overlay, picking) { arranged, asked, over, picked ->
        val directory = arranged.directory
        val (chosen, list) = arranged.listed ?: return@combine IssueListState(
            directory = directory,
            failure = asked.failure
        )
        val sections = arranged.sections
        val about = when (over) {
            is ListOverlay.Actions -> over.issueId
            is ListOverlay.Property -> over.issueId
            is ListOverlay.Peek -> over.issueId
            else -> null
        }
        IssueListState(
            title = chosen.source.title,
            filter = chosen.source.mine,
            choice = chosen.choice,
            sections = sections,
            loading = !list.loaded && asked.failure == null && sections.isEmpty(),
            refreshing = asked.refreshing,
            loadingMore = asked.loadingMore,
            hasMore = list.hasMore,
            failure = asked.failure,
            overlay = over,
            acting = list.issues.firstOrNull { it.id == about },
            directory = directory,
            narrows = chosen.source.asks.saved == null,
            columns = arranged.columns,
            asks = chosen.query
        ).let { shown ->
            // Only rows that are shown can be pointed at or selected.
            val order = shown.order
            shown.copy(cursor = picked.cursor?.takeIf { it in order }, selection = picked.selection.within(order))
        }
    }

    private val view: Flow<SavedView?> = from.browse.views.map { views ->
        (subject as? ListSubject.View)?.let { own -> views?.firstOrNull { it.id == own.id } }
    }

    val state = combine(shownList, missing, kept, view, insights) { list, gone, favorite, saved, figures ->
        list.copy(
            insights = figures,
            missing = gone,
            loading = list.loading && !gone,
            favorite = favorite,
            savedView = saved,
            canEditView = saved != null && saved.ownerId == me,
            team = (subject as? ListSubject.Team)?.id
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), IssueListState())

    init {
        // Every list, and every way of seeing it, is asked for when it is first shown.
        viewModelScope.launch { chosen.filterNotNull().collect { ask(it, force = false) } }
        if (subject is ListSubject.View) askViews(force = false)
        remember()
    }

    /** A team or a view opened is offered again by search. */
    private fun remember() {
        val own = favorite() ?: return
        viewModelScope.launch {
            val name = chosen.mapNotNull { it?.source?.title?.takeIf(String::isNotEmpty) }.first()
            from.browse.viewed(own.copy(name = name))
        }
    }

    /** Another of the three lists: the rows of the one before are not shown under its name. */
    fun choose(list: MyIssuesFilter) {
        if (list == which.value) return
        asking.value = Asking()
        overlay.value = null
        picking.value = Picking()
        which.value = list
    }

    /** The screen is in front: ask again if what is kept has aged. */
    fun shown() {
        chosen.value?.let { ask(it, force = false) }
    }

    /** The person asks for the latest. */
    fun refresh() {
        if (subject is ListSubject.View) askViews(force = true)
        val chosen = chosen.value ?: return
        asking.update { it.copy(refreshing = true) }
        ask(chosen, force = true)
    }

    /** The next page, when the end of the list is near. One request at a time. */
    fun loadMore() {
        val asked = chosen.value ?: return
        if (asking.value.loadingMore || !state.value.hasMore) return
        asking.update { it.copy(loadingMore = true, failure = null) }
        viewModelScope.launch {
            val failure = attempt { from.issues.loadMore(asked.query) }
            if (chosen.value == asked) asking.update { it.copy(loadingMore = false, failure = failure) }
        }
    }

    /** Show the figures about the list beside it, or hide them. */
    fun toggleInsights() = insights.update { !it }

    fun open(what: ListOverlay) {
        overlay.value = what
    }

    fun close() {
        overlay.value = null
    }

    /**
     * Keep this list as a view of `scope`, or, on a view's own list, change its name and scope. The
     * views are read again, and what happened is said over the screen.
     */
    fun saveView(name: String, scope: ViewScope) {
        val shown = state.value
        val own = shown.savedView
        val draft = ViewDraft(
            id = own?.id,
            name = name.trim(),
            teamId = if (scope == ViewScope.Team) shown.team ?: own?.teamId else null,
            shared = scope != ViewScope.Me,
            layout = if (own == null) shown.choice.filter to shown.choice.view else null
        )
        overlay.value = null
        viewModelScope.launch {
            val failure = attempt { from.browse.saveView(draft) }
            from.announcements.say(
                Announcement(
                    if (failure ==
                        null
                    ) {
                        SharedWords.saidViewSaved
                    } else {
                        SharedWords.saidViewNotSaved
                    }
                )
            )
        }
    }

    /** Let the view this list is of go. */
    fun deleteView() {
        val own = state.value.savedView ?: return
        overlay.value = null
        viewModelScope.launch {
            val failure = attempt { from.browse.deleteView(own.id) }
            from.announcements.say(
                Announcement(
                    if (failure ==
                        null
                    ) {
                        SharedWords.saidViewDeleted
                    } else {
                        failure.said(SharedWords.saidViewNotDeleted)
                    }
                )
            )
        }
    }

    /** See this list another way, which is remembered. */
    fun see(choice: ListChoice) {
        val chosen = chosen.value ?: return
        if (choice == chosen.choice) return
        asking.value = Asking()
        viewModelScope.launch { from.issues.choose(chosen.source.name, choice) }
    }

    /** Change the issues the overlay is about. */
    fun edit(edit: IssueEdit) {
        val targets = when (val over = overlay.value) {
            is ListOverlay.Property -> over.targets
            is ListOverlay.Actions -> over.targets
            else -> return
        }
        val shown = state.value.acting
        viewModelScope.launch {
            if (edit !is IssueEdit.Labels || targets.size == 1 || shown == null) {
                targets.forEach { from.issues.edit(it, edit) }
                return@launch
            }
            // Labels added to or taken off the issue shown are added to or taken off each, so that
            // their other labels stay.
            val added = edit.labelIds - shown.labelIds.toSet()
            val removed = shown.labelIds.toSet() - edit.labelIds.toSet()
            val issues = listed.first()?.second?.issues.orEmpty().associateBy { it.id }
            for (id in targets) {
                val had = issues[id]?.labelIds ?: continue
                val now = (had - removed) + added.filter { it !in had }
                if (now != had) from.issues.edit(id, IssueEdit.Labels(now))
            }
        }
    }

    /**
     * Put a card in a column of the board at a place, `index` of the column's other cards before it.
     * It takes on what the column stands for (a status, a priority…), is ranked among the others,
     * and, when it changed column, is said to have moved, with Undo.
     */
    fun moveCard(move: CardMove) {
        val shown = state.value
        land(move, shown, shown.columns, ranked = true)
    }

    /**
     * A row of the list dropped on the heading of a group, or on one of its rows: the issue takes
     * on what the group stands for, as a card put in that column does, with Undo; it is not
     * ranked, as the list is not in the order of a board.
     */
    fun dropOnGroup(issueId: String, group: String) {
        val shown = state.value
        val section = shown.sections.firstOrNull { it.key == group } ?: return
        if (section.rows.any { it.id == issueId }) return
        val columns = shown.sections.map { it.asColumn() }
        land(CardMove(issueId, group, section.rows.size), shown, columns, ranked = false)
    }

    /** A row of the list dropped on another with Alt: the issue becomes a sub-issue of it, with Undo. */
    fun adopt(issueId: String, parentId: String) {
        if (issueId == parentId) return
        viewModelScope.launch {
            val issues = listed.first()?.second?.issues.orEmpty()
            val issue = issues.firstOrNull { it.id == issueId } ?: return@launch
            val parent = issues.firstOrNull { it.id == parentId } ?: return@launch
            if (issue.parentId == parentId) return@launch
            if (!mayAdopt(issues.associate { it.id to it.parentId }, issueId, parentId)) {
                from.announcements.say(Announcement(SharedWords.saidOwnAncestor))
                return@launch
            }
            val failure = attempt { from.issues.edit(issueId, IssueEdit.Parent(parentId)) }
            chosen.value?.let { ask(it, force = true) }
            if (failure != null) {
                from.announcements.say(Announcement(SharedWords.saidNotMoved(issue.identifier)))
            } else {
                from.announcements.say(
                    Announcement(
                        SharedWords.saidSubIssueOf(issue.identifier, parent.identifier),
                        SharedWords.saidUndo
                    ) {
                        from.issues.edit(issueId, IssueEdit.Parent(issue.parentId))
                        chosen.value?.let { ask(it, force = true) }
                    }
                )
            }
        }
    }

    private fun land(move: CardMove, shown: IssueListState, columns: List<BoardColumn>, ranked: Boolean) {
        val column = columns.firstOrNull { it.key == move.column } ?: return
        val grouping = shown.choice.view.grouping
        val old = columns.firstOrNull { c -> c.rows.any { it.id == move.issueId } } ?: return
        val others = column.rows.map { it.id }.filter { it != move.issueId }
        val before = old.rows.map { it.id }.filter { it != move.issueId }
        val oldIndex = old.rows.indexOfFirst { it.id == move.issueId }
        viewModelScope.launch {
            val issue = listed.first()?.second?.issues?.firstOrNull { it.id == move.issueId } ?: return@launch
            val landing = landing(grouping, column, issue, shown.directory)
            if (landing is Landing.Refused) {
                from.announcements.say(Announcement(landing.why))
                return@launch
            }
            val edit = (landing as? Landing.Edit)?.edit
            val back = edit?.let { undoing(it, issue) }
            val failure = attempt {
                edit?.let { from.issues.edit(move.issueId, it) }
                if (ranked) from.actions.place(move.issueId, others, move.index.coerceIn(0, others.size))
            }
            chosen.value?.let { ask(it, force = true) }
            if (failure != null) {
                from.announcements.say(Announcement(SharedWords.saidCardNotMoved))
            } else if (edit != null) {
                from.announcements.say(
                    Announcement(SharedWords.saidMovedTo(issue.identifier, column.name), SharedWords.saidUndo) {
                        back?.let { from.issues.edit(move.issueId, it) }
                        if (ranked) from.actions.place(move.issueId, before, oldIndex.coerceIn(0, before.size))
                        chosen.value?.let { ask(it, force = true) }
                    }
                )
            }
        }
    }

    /** Whether `command` is a key of the board, which then did it: the cursor goes, or the card with it. */
    private fun boardKey(command: Command, shown: IssueListState): Boolean {
        val cursor = shown.cursor
        val goes = BOARD_MOVES[command]
        val carries = CARD_MOVES[command]
        when {
            goes != null -> {
                val next = moveOnBoard(shown.columns, cursor, goes.first, goes.second)
                picking.update { it.copy(cursor = next) }
            }

            carries != null && cursor != null ->
                cardMoveByKey(shown.columns, cursor, carries.first, carries.second)?.let(::moveCard)

            else -> return false
        }
        return true
    }

    /** Space on a row of a list: a quick look at it. A board's cards have none. */
    private fun peekAtCursor(shown: IssueListState): ListKey {
        val cursor = shown.cursor
        if (cursor == null || shown.choice.view.layout == ListLayout.Board) return ListKey.Ignored
        overlay.value = ListOverlay.Peek(cursor)
        return ListKey.Done
    }

    /** The keys while the peek is open: it closes, opens the issue, or moves to a neighbour. */
    private fun peeking(command: Command, shown: IssueListState, peek: ListOverlay.Peek): ListKey = when (command) {
        Command.TogglePeek, Command.ClearSelection -> {
            overlay.value = null
            ListKey.Done
        }

        Command.OpenIssue -> {
            overlay.value = null
            ListKey.Open(peek.issueId)
        }

        Command.SelectNext, Command.SelectPrevious -> {
            val delta = if (command == Command.SelectNext) 1 else -1
            val next = moveCursor(shown.order, peek.issueId, delta)
            pick { it.copy(cursor = next) }
            overlay.value = ListOverlay.Peek(next ?: peek.issueId)
            ListKey.Done
        }

        // Nothing else reaches the list behind the card.
        else -> ListKey.Done
    }

    /** A key's command, where nothing lies over the list. */
    fun key(command: Command): ListKey {
        val shown = state.value
        val peek = shown.overlay as? ListOverlay.Peek
        if (peek != null) return peeking(command, shown, peek)
        if (shown.overlay != null) return ListKey.Ignored
        if (command == Command.TogglePeek) return peekAtCursor(shown)
        val order = shown.order
        val cursor = shown.cursor
        val selection = shown.selection
        val property = PICKED[command]
        val onBoard = shown.choice.view.layout == ListLayout.Board
        return when {
            command == Command.CreateIssue -> ListKey.Compose

            command == Command.OpenHelp -> ListKey.Help

            command == Command.ToggleInsights -> toggleInsights().let { ListKey.Done }

            command == Command.ToggleListBoard -> {
                val view = shown.choice.view
                val layout = if (view.layout == ListLayout.Board) ListLayout.List else ListLayout.Board
                see(shown.choice.copy(view = view.copy(layout = layout)))
                ListKey.Done
            }

            order.isEmpty() -> ListKey.Ignored

            onBoard && boardKey(command, shown) -> ListKey.Done

            command == Command.SelectNext || command == Command.SelectPrevious -> {
                val delta = if (command == Command.SelectNext) 1 else -1
                pick { it.copy(cursor = moveCursor(order, cursor, delta)) }
            }

            command == Command.ExtendSelectionUp || command == Command.ExtendSelectionDown -> {
                val extended = selection.extend(cursor, if (command == Command.ExtendSelectionUp) -1 else 1, order)
                pick { Picking(extended.cursor, extended.selection) }
            }

            command == Command.SelectAll -> pick { it.copy(selection = selection.selectAll(order)) }

            command == Command.ClearSelection -> when {
                !selection.isEmpty -> pick { it.copy(selection = selection.cleared()) }
                cursor != null -> pick { it.copy(cursor = null) }
                else -> ListKey.Ignored
            }

            cursor == null -> ListKey.Ignored

            command == Command.ToggleSelect -> pick { it.copy(selection = selection.toggle(cursor)) }

            command == Command.OpenIssue -> ListKey.Open(cursor)

            command == Command.OpenIssueMenu -> menu(cursor).let { ListKey.Done }

            property != null -> {
                overlay.value = ListOverlay.Property(cursor, property, selection.targets(cursor, order))
                ListKey.Done
            }

            else -> ListKey.Ignored
        }
    }

    /** A click with Shift (a range) or the main modifier (one more): true when it selected. */
    fun click(id: String, shift: Boolean, primary: Boolean): Boolean {
        val shown = state.value
        val result = shown.selection.click(id, shift, primary, shown.order)
        picking.update { Picking(id, result.selection) }
        return result.selecting
    }

    /** The keyboard's focus came to a row: the cursor follows it. */
    fun point(id: String) = picking.update { it.copy(cursor = id) }

    /** The menu of a row: for the whole selection when the row is in it. */
    fun menu(id: String) {
        val shown = state.value
        overlay.value = ListOverlay.Actions(id, shown.selection.targets(id, shown.order))
    }

    /** One property of every selected issue. */
    fun pickForSelection(property: IssueProperty) {
        val shown = state.value
        val targets = shown.order.filter { it in shown.selection.selected }
        val first = targets.firstOrNull() ?: return
        overlay.value = ListOverlay.Property(first, property, targets)
    }

    fun clearSelection() = picking.update { it.copy(selection = ListSelection()) }

    /**
     * What the Copy page's entries put on the clipboard, one line per issue an action on
     * `id` reaches, said over the screen; null when nothing can be copied.
     */
    fun clipboard(action: IssueAction, id: String): String? {
        val shown = state.value
        val rows = shown.sections.flatMap { it.rows }.associateBy { it.id }
        val copied = shown.targets(id).mapNotNull { rows[it] }.filter { it.identifier.isNotEmpty() }
        val workspace = from.session.workspaceSlug
        val lines = when (action) {
            IssueAction.CopyId -> copied.map { it.identifier }

            IssueAction.CopyTitle -> copied.map { it.title }

            IssueAction.CopyBranch -> {
                val me = shown.directory?.let { it.person(it.myId) }?.name.orEmpty()
                copied.map { branchName(me, it.identifier, it.title) }
            }

            IssueAction.CopyUrl -> if (workspace == null) {
                emptyList()
            } else {
                copied.map { "${from.session.server}/app/$workspace/issue/${it.identifier}" }
            }

            else -> emptyList()
        }
        if (lines.isEmpty()) return null
        from.announcements.say(
            Announcement(
                if (lines.size ==
                    1
                ) {
                    SharedWords.saidCopied
                } else {
                    SharedWords.saidCopiedMany(lines.size)
                }
            )
        )
        return lines.joinToString("\n")
    }

    /**
     * An entry of [rowMenu] chosen for `id`. The pages open the property's sheet over every issue
     * reached; Open and Copy are the screen's to do.
     */
    fun perform(action: IssueAction, id: String) {
        val ids = state.value.targets(id)
        val property = ACTION_PROPERTIES[action]
        if (property != null) {
            overlay.value = ListOverlay.Property(id, property, ids)
            return
        }

        // Archive or delete, with Undo; what was selected goes with them.
        fun setAside(one: (String) -> String, many: (Int) -> String, put: suspend (String, Boolean) -> Unit) {
            val rows = state.value.sections.flatMap { it.rows }.associateBy { it.id }
            val first = rows[ids.first()]?.identifier?.ifEmpty { null } ?: SharedWords.listIssue
            val said = if (ids.size == 1) one(first) else many(ids.size)
            clearSelection()
            viewModelScope.launch {
                ids.forEach { put(it, true) }
                from.announcements.say(Announcement(said, SharedWords.saidUndo) { ids.forEach { put(it, false) } })
            }
        }
        when (action) {
            IssueAction.AssignToMe -> viewModelScope.launch {
                ids.forEach { from.issues.edit(it, IssueEdit.Assignee(me)) }
            }

            IssueAction.Duplicate -> viewModelScope.launch {
                if (attempt { from.actions.duplicate(id) } == null) {
                    from.announcements.say(Announcement(SharedWords.saidDuplicated))
                }
            }

            IssueAction.Archive -> setAside(SharedWords::saidArchived, SharedWords::saidArchivedMany) { issue, on ->
                from.actions.archive(issue, on)
            }

            IssueAction.Delete -> setAside(SharedWords::saidDeleted, SharedWords::saidDeletedMany) { issue, on ->
                from.actions.trash(issue, on)
            }

            else -> Unit
        }
    }

    private fun pick(change: (Picking) -> Picking): ListKey {
        picking.update(change)
        return ListKey.Done
    }

    /** Keep this team or view at hand, or let it go. */
    fun toggleFavorite() {
        val own = favorite() ?: return
        viewModelScope.launch { from.browse.toggleFavorite(own.copy(name = state.value.title)) }
    }

    /** What this list is kept at hand as; one's own lists and a project's are not. */
    private fun favorite(): Favorite? = when (subject) {
        is ListSubject.Team -> Favorite(FavoriteKind.Team, subject.id, "")
        is ListSubject.View -> Favorite(FavoriteKind.View, subject.id, "")
        ListSubject.Mine, is ListSubject.Project, is ListSubject.Cycle -> null
    }

    private fun askViews(force: Boolean) {
        viewModelScope.launch {
            val failure = attempt { from.browse.refreshViews(force) }
            asking.update { it.copy(failure = failure) }
        }
    }

    private fun ask(asked: Chosen, force: Boolean) {
        viewModelScope.launch {
            val failure = attempt { from.issues.refresh(asked.query, force) }
            if (chosen.value == asked) {
                asking.update { it.copy(refreshing = false, failure = failure) }
            }
        }
    }

    private suspend fun attempt(request: suspend () -> Unit): Failure? = try {
        request()
        null
    } catch (failed: TrackletException) {
        failed.failure
    }
}

/** What an action on `id` reaches: the selection when `id` is in it, else `id` alone. */
private fun IssueListState.targets(id: String): List<String> = selection.targets(id, order)

/**
 * The desktop's menu of the issues an action on `id` reaches, without what a list cannot do here
 * yet (the iPad's right click). The Copy page is [listCopyEntries].
 */
fun IssueListState.rowMenu(id: String): List<MenuItem> {
    val targets = targets(id)
    val mayDelete = sections.asSequence().flatMap { it.rows }.filter { it.id in targets }
        .all { directory?.mayDelete(it.creatorId) != false }
    return issueMenu(MenuFacts(count = targets.size, onIssuePage = false, mayDelete = mayDelete)).filter { item ->
        item !is MenuItem.Entry || item.action in LIST_ACTIONS
    }
}

/** The entries of the Copy page that a list offers. */
fun listCopyEntries(): List<MenuItem.Entry> = copyMenu().filter { it.action in LIST_ACTIONS }

/** The property page each menu entry opens. */
private val ACTION_PROPERTIES = mapOf(
    IssueAction.Status to IssueProperty.Status,
    IssueAction.Assign to IssueProperty.Assignee,
    IssueAction.Priority to IssueProperty.Priority,
    IssueAction.Labels to IssueProperty.Labels,
    IssueAction.DueDate to IssueProperty.Due,
    IssueAction.Estimate to IssueProperty.Estimate,
    IssueAction.Project to IssueProperty.Project,
    IssueAction.Cycle to IssueProperty.Cycle
)

/** What a list's menu does here; the rest of the desktop's needs the issue's own page for now. */
private val LIST_ACTIONS = setOf(
    IssueAction.Status,
    IssueAction.Assign,
    IssueAction.AssignToMe,
    IssueAction.Priority,
    IssueAction.Labels,
    IssueAction.DueDate,
    IssueAction.Estimate,
    IssueAction.Project,
    IssueAction.Cycle,
    IssueAction.Duplicate,
    IssueAction.Copy,
    IssueAction.Open,
    IssueAction.Archive,
    IssueAction.Delete,
    IssueAction.CopyId,
    IssueAction.CopyUrl,
    IssueAction.CopyBranch,
    IssueAction.CopyTitle
)
