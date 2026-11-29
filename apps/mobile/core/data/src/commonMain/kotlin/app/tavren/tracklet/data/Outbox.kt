package app.tavren.tracklet.data

import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.TrackletException
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** A change the server would not take, which is therefore undone on the phone. */
data class Refusal(val change: Change, val failure: Failure)

/** What has been done here and not yet received by the server. */
interface Sync {
    /** How many changes wait. */
    val waiting: Flow<Int>

    val refusals: Flow<Refusal>

    /** Begin sending, for the life of the app. */
    fun start()

    /** Try now what is waiting for a better moment, as when the app comes to the front. */
    fun retry()
}

private const val FIRST_WAIT = 2_000L
private const val LONGEST_WAIT = 60_000L

/** How an attempt to send a change went. */
private enum class Outcome {
    /** The server answered it, yes or no: it leaves the queue. */
    Settled,

    /** The server was not reached. */
    Later,

    /** An answer the app could not read, or an error of the server. */
    Unreadable,
    SignedOut
}

/** An answer the app cannot read, this many times over, will not become readable. */
private const val UNREADABLE_LIMIT = 8

/**
 * The queue of changes: kept in the database, sent one at a time in the order they were made,
 * each under its own idempotency key, so that nothing is lost to a closed app and nothing is
 * done twice by a lost answer.
 */
class Outbox(
    private val places: Places,
    private val session: SessionRepository,
    private val sender: ChangeSender,
    private val fetches: Fetches,
    private val signals: Signals,
    private val scope: CoroutineScope
) : Sync {
    /** Counts the calls to retry. */
    private val calls = MutableStateFlow(0)
    private val refused = MutableSharedFlow<Refusal>(extraBufferCapacity = 16)
    override val refusals = refused.asSharedFlow()

    /** In every workspace: what is not sent is lost by signing out, wherever it was done. */
    @OptIn(ExperimentalCoroutinesApi::class)
    override val waiting = places.all.flatMapLatest { all ->
        val counts = all.map { place -> place.store.pending().map { it.size }.catch { emit(0) } }
        if (counts.isEmpty()) flowOf(0) else combine(counts) { it.sum() }
    }.distinctUntilChanged()
    private var started = false

    @OptIn(ExperimentalCoroutinesApi::class)
    override fun start() {
        if (started) return
        started = true
        // One queue for each workspace, so that leaving one does not strand what was done there.
        scope.launch {
            places.all.collectLatest { all ->
                coroutineScope { all.forEach { place -> launch { drain(place) } } }
            }
        }
    }

    private suspend fun drain(place: Place) = place.store.pending()
        .map { it.firstOrNull() }
        .distinctUntilChangedBy { it?.id }
        .collectLatest { next -> if (next != null) deliver(place, next) }

    override fun retry() {
        calls.update { it + 1 }
    }

    @OptIn(ExperimentalUuidApi::class)
    internal suspend fun add(change: Change) {
        val place = places.require()
        // The queue's own flow wakes the sender.
        place.store.add(PendingChange(Uuid.random().toString(), change, fetches.time()))
    }

    /** Send `next` until the server has answered it one way or the other. */
    private suspend fun deliver(place: Place, next: PendingChange) {
        var wait = FIRST_WAIT
        var unreadable = 0
        var outcome: Outcome
        do {
            session.state.first { it is SessionState.SignedIn }
            // A call to retry made before this attempt is answered by it.
            val called = calls.value
            outcome = attempt(place, next)
            if (outcome == Outcome.Unreadable && ++unreadable >= UNREADABLE_LIMIT) {
                refused.emit(Refusal(next.change, Failure.Unexpected))
                outcome = Outcome.Settled
            }
            if (outcome != Outcome.Settled && outcome != Outcome.SignedOut) {
                withTimeoutOrNull(wait) { calls.first { it != called } }
                // Behind, nothing is tried again until the app is back.
                signals.inFront.first { it }
                wait = (wait * 2).coerceAtMost(LONGEST_WAIT)
            }
        } while (outcome == Outcome.Later || outcome == Outcome.Unreadable)
        // A session that ended keeps its queue for the next sign-in.
        if (outcome == Outcome.Settled) {
            place.store.remove(next.id)
            // Sent or refused, the file's bytes are no longer needed.
            (next.change as? Change.Attach)?.let { place.store.dropFile(it.attachmentId) }
        }
    }

    /** One try at sending `next`. */
    private suspend fun attempt(place: Place, next: PendingChange): Outcome = try {
        sender.send(place, next, onScreen = place === places.now.value)
        Outcome.Settled
    } catch (failed: TrackletException) {
        when (val failure = failed.failure) {
            Failure.SignedOut -> {
                session.expired()
                Outcome.SignedOut
            }

            // A newer app will send it.
            Failure.Unreachable, Failure.Outdated -> Outcome.Later

            Failure.Unexpected -> Outcome.Unreadable

            else -> {
                // Putting away what is already gone is no news to anyone.
                val moot = failure == Failure.NotFound && next.change.putsAway
                if (!moot) refused.emit(Refusal(next.change, failure))
                Outcome.Settled
            }
        }
    }

    private val Change.putsAway: Boolean
        get() = this is Change.ReadNotice || this is Change.ArchiveNotice || this is Change.SnoozeNotice ||
            this is Change.Unrelate || this is Change.ForgetReminder || this is Change.DeleteComment
}
