package app.tavren.tracklet.data

import app.tavren.tracklet.database.Kept
import app.tavren.tracklet.model.Changes
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.LiveEvent
import app.tavren.tracklet.model.TrackletException
import app.tavren.tracklet.network.TrackletApi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch

/** What keeps the app current while it is in front. The platform says when it is. */
interface Live {
    /** Begin, for the life of the app. */
    fun start()

    fun inFront(inFront: Boolean)
}

private const val FIRST_WAIT = 1_000L
private const val LONGEST_WAIT = 30_000L

/** Changes arriving together are fetched together. */
private const val SETTLE_MILLIS = 300L

/**
 * Listens to the current workspace's stream while the app is in front. Each change marks what it
 * touches as old and fetches again what of that is on screen; the point reached is kept, so that
 * coming back asks only for what was missed. Behind, nothing is asked of the server.
 */
class DefaultLive(
    private val api: TrackletApi,
    private val places: Places,
    private val session: SessionRepository,
    private val fetches: Fetches,
    private val outbox: Sync,
    private val signals: Signals,
    private val shown: Shown,
    private val scope: CoroutineScope
) : Live {
    private var started = false

    override fun inFront(inFront: Boolean) {
        signals.inFront.value = inFront
    }

    override fun start() {
        if (started) return
        started = true
        scope.launch {
            combine(signals.inFront, session.state, places.now) { front, state, place ->
                place.takeIf { front && state is SessionState.SignedIn }
            }
                .distinctUntilChanged()
                .collectLatest { place ->
                    signals.followed.value = false
                    if (place != null) attend(place)
                }
        }
    }

    private suspend fun attend(place: Place) = coroutineScope {
        outbox.retry()
        // A session ended elsewhere, or a workspace left, is heard of here.
        launch { session.check() }
        // One signal waits at most: what it asks for is read when it is served.
        val due = Channel<Unit>(Channel.CONFLATED)
        launch {
            due.receiveAsFlow().collect {
                delay(SETTLE_MILLIS)
                shown.refresh()
            }
        }
        listen(place) { due.trySend(Unit) }
    }

    private suspend fun listen(place: Place, changed: () -> Unit) {
        var wait = FIRST_WAIT
        while (true) {
            try {
                api.events(place.workspace, place.store.cursor()).collect { event ->
                    wait = FIRST_WAIT
                    hear(place, event, changed)
                }
            } catch (failed: TrackletException) {
                when (failed.failure) {
                    Failure.SignedOut -> return session.expired()

                    // Only a newer app can go on.
                    Failure.Outdated -> return

                    // Without the stream, what is on screen is asked for as it ages.
                    else -> changed()
                }
            }
            signals.followed.value = false
            delay(wait)
            wait = (wait * 2).coerceAtMost(LONGEST_WAIT)
        }
    }

    private suspend fun hear(place: Place, event: LiveEvent, changed: () -> Unit) {
        val cursor = when (event) {
            is LiveEvent.Ready -> {
                if (!event.resumed) outdate(place, Touched.EVERYTHING)
                // A server that names no point cannot say later what was missed.
                signals.followed.value = event.cursor != null
                event.cursor
            }

            is LiveEvent.Changed -> {
                outdate(place, touched(event.changes))
                event.changes.cursor
            }

            is LiveEvent.Resync -> {
                outdate(place, Touched.EVERYTHING)
                event.cursor
            }
        }
        // Kept only once what it covers is marked old: a closed app asks again from before.
        if (cursor != null) place.store.saveCursor(cursor)
        if (event != LiveEvent.Ready(cursor, resumed = true)) changed()
    }

    private suspend fun outdate(place: Place, touched: Touched) {
        if (touched.gone.isNotEmpty()) place.store.forget(touched.gone)
        touched.names.forEach { fetches.outdate(place, it) }
    }
}

/** What a change makes old, and the issues it takes away. */
internal data class Touched(val names: List<String>, val gone: List<String> = emptyList()) {
    companion object {
        val EVERYTHING = Touched(
            listOf(
                Kept.DIRECTORY,
                Kept.INBOX,
                Kept.LISTS,
                Kept.DETAILS,
                Kept.PROJECTS,
                Kept.VIEWS,
                Kept.DEPENDENCIES,
                Kept.UPDATES,
                Kept.MAIL_PREFS
            )
        )
    }
}

/** Kinds of rows, as the server names them, that the names of a workspace are made of. */
private val naming = setOf(
    "workspace", "team", "user", "membership", "workflow_state", "label", "project", "project_team", "cycle",
    "cycle_archive", "team_estimate", "team_profile", "user_avatar", "project_icon"
)

/** Kinds whose rows move issues between, within or out of lists. */
private val listing = setOf(
    "issue", "issue_activity", "issue_milestone", "issue_trash", "issue_triage", "membership", "team",
    "team_triage", "workflow_state"
)

/** What makes someone follow an issue: speaking in it, or hearing of it. */
private val following = setOf("comment", "notification")

private val noticing = setOf("document", "issue", "notification", "notification_state")

/** Kinds a project's name, standing or progress is made of. */
private val projecting = setOf(
    "issue",
    "issue_trash",
    "project",
    "project_plan",
    "project_team",
    "project_update",
    "workflow_state"
)

/** Kinds that show on an issue's page. */
private val paging = setOf(
    "issue", "issue_activity", "issue_history", "issue_relation", "issue_trash", "issue_triage", "issue_milestone",
    "comment", "reaction", "attachment", "git_link", "issue_workspace",
    "issue_description_version"
)

internal fun touched(changes: Changes): Touched {
    // Blocking someone changes what every screen reads, whichever device did it.
    if ("user_block" in changes.models) return Touched.EVERYTHING
    fun any(of: Set<String>) = changes.models.any { it in of }
    val names = buildList {
        if (any(naming)) add(Kept.DIRECTORY)
        if (any(listing)) {
            add(Kept.LISTS)
        } else if (any(following)) {
            add(Kept.list(IssueQuery(subscribed = true).key))
        }
        if (any(noticing)) add(Kept.INBOX)
        if (any(projecting)) add(Kept.PROJECTS)
        if ("view" in changes.models) add(Kept.VIEWS)
        if ("project_dependency" in changes.models) add(Kept.DEPENDENCIES)
        if ("email_prefs" in changes.models) add(Kept.MAIL_PREFS)
        if ("favorite" in changes.models) add(Kept.SHORTCUTS)
        if ("project_update" in changes.models) add(Kept.UPDATES)
        val issues = changes.issues
        when {
            issues != null -> addAll(issues.map(Kept::detail))
            any(paging) -> add(Kept.DETAILS)
        }
    }
    return Touched(names, changes.removed["issue"].orEmpty())
}
