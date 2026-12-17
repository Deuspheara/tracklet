package app.tavren.tracklet.data

import app.tavren.tracklet.database.LocalStore
import app.tavren.tracklet.database.LocalStores
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** The signed-in person in one workspace, and what the phone keeps of it. */
class Place internal constructor(val account: String, val workspace: String, val store: LocalStore) {
    internal val name = storeName(account, workspace)
}

private fun storeName(account: String, workspace: String) = "tracklet-$account-$workspace"

/** Where the app is: set by sign-in, read by every repository. */
class Places(private val stores: LocalStores) {
    private val current = MutableStateFlow<Place?>(null)
    val now = current.asStateFlow()

    private val held = MutableStateFlow<List<Place>>(emptyList())

    /** Every workspace of the signed-in person that is open, where the app is among them. */
    val all = held.asStateFlow()
    private val opened = mutableMapOf<String, LocalStore>()
    private val lock = Mutex()

    /** Open what is kept of a workspace without going there, so that its unsent changes go. */
    suspend fun open(account: String, workspace: String): Place {
        stores.awaitReadable()
        return lock.withLock { opened(account, workspace) }
    }

    suspend fun enter(account: String, workspace: String): Place {
        stores.awaitReadable()
        return lock.withLock { opened(account, workspace).also { current.value = it } }
    }

    private fun opened(account: String, workspace: String): Place {
        held.value.firstOrNull { it.account == account && it.workspace == workspace }?.let { return it }
        val name = storeName(account, workspace)
        val store = opened.getOrPut(name) { stores.open(name) }
        return Place(account, workspace, store).also { place -> held.update { it + place } }
    }

    /** Nobody is here any more. What is kept stays until it is erased. */
    fun leave() {
        current.value = null
        held.value = emptyList()
    }

    /** Remove what was kept of one workspace, leaving it first if the app is there. */
    suspend fun erase(account: String, workspace: String) = lock.withLock {
        val name = storeName(account, workspace)
        if (current.value?.name == name) current.value = null
        held.update { places -> places.filterNot { it.name == name } }
        opened.remove(name)?.close()
        stores.delete(name)
    }

    /** The place, or the failure of having none. */
    internal fun require(): Place = current.value ?: throw TrackletException(Failure.SignedOut)

    /** What `read` gives of the place the app is in, and `none` while it is nowhere. */
    @OptIn(ExperimentalCoroutinesApi::class)
    internal fun <T> watch(none: T, read: (Place) -> Flow<T>): Flow<T> = current.flatMapLatest { place ->
        // A store closed by signing out ends its flows with an error nobody needs to hear.
        if (place == null) flowOf(none) else read(place).catch { emit(none) }
    }
}
