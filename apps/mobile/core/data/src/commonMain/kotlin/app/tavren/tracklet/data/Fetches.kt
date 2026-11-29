package app.tavren.tracklet.data

import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import kotlin.time.Clock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * Asks the server for what is shown, once: while a request for a thing runs, whoever else wants it
 * waits for the same one, and what was received a moment ago is not asked for again. A request
 * outlives the screen that began it, so that its answer is kept.
 *
 * A session the server no longer knows ends here.
 */
class Fetches(
    private val places: Places,
    private val session: SessionRepository,
    parent: CoroutineScope,
    private val signals: Signals,
    private val now: () -> Long = { Clock.System.now().toEpochMilliseconds() }
) {
    // A request that fails is its waiters' to handle, and nobody else's.
    private val scope = CoroutineScope(parent.coroutineContext + SupervisorJob(parent.coroutineContext[Job]))
    private val lock = Mutex()
    private val running = mutableMapOf<String, Deferred<Unit>>()

    /** The time answers are stamped with. */
    internal fun time(): Long = now()

    /**
     * Keep `what` up to date: run `load` unless it ran for `what` less than `maxAge` milliseconds
     * ago. `force` asks again whatever the age.
     */
    internal suspend fun refresh(what: String, maxAge: Long, force: Boolean, load: suspend (Place) -> Unit) {
        val place = places.require()
        if (!force) {
            val kept = guarded { place.store.keptAt(what) }
            if (kept != null && stillHolds(kept, maxAge)) return
        }
        once("${place.name}/$what") { load(place) }
    }

    /**
     * Whether an answer received at `kept` needs no asking again. While every change reaches the
     * phone, age says nothing: only what a change made old, marked by a time of zero, does.
     */
    private fun stillHolds(kept: Long, maxAge: Long): Boolean {
        val followed = signals.followed.value && kept > 0
        return followed || now() - kept < maxAge
    }

    /** Mark what is named `what` (see `Kept`) as old, in `place`. */
    internal suspend fun outdate(place: Place, what: String) {
        // An answer already on its way may predate the change: it must not count as newer.
        val flying = lock.withLock { running.filterKeys { it.startsWith("${place.name}/$what") }.values.toList() }
        flying.joinAll()
        guarded { place.store.outdate(what) }
    }

    /** Run `block` as the caller's own request: it stops when the caller does. */
    internal suspend fun <T> owned(block: suspend () -> T): T = try {
        guarded(block)
    } catch (failed: TrackletException) {
        if (failed.failure == Failure.SignedOut) session.expired()
        throw failed
    }

    /** Run `block` unless one of this `name` is running, and wait for it. */
    internal suspend fun once(name: String, block: suspend () -> Unit) {
        val job = lock.withLock {
            running[name] ?: scope.async(start = CoroutineStart.LAZY) {
                try {
                    guarded(block)
                } finally {
                    withContext(NonCancellable) { lock.withLock { running.remove(name) } }
                }
            }.also { running[name] = it }
        }
        try {
            job.await()
        } catch (failed: TrackletException) {
            if (failed.failure == Failure.SignedOut) session.expired()
            throw failed
        }
    }

    /** Whatever goes wrong reads as a failure a screen can show. */
    private suspend fun <T> guarded(block: suspend () -> T): T = try {
        block()
    } catch (known: TrackletException) {
        throw known
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (cause: Exception) {
        throw TrackletException(Failure.Unexpected, cause)
    }
}

/** How old an answer may be before it is asked for again, in milliseconds. */
internal object Fresh {
    const val DIRECTORY = 5 * 60_000L
    const val LIST = 30_000L
    const val DETAIL = 30_000L
    const val INBOX = 30_000L
    const val BROWSE = 60_000L
}
