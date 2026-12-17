package app.tavren.tracklet.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class PlacesTest {
    private val stores = FakeStores()
    private val places = Places(stores)

    @Test
    fun nothingIsOpenedWhileWhatIsKeptCannotBeRead() = runTest {
        val locked = CompletableDeferred<Unit>()
        stores.locked = locked

        launch { places.enter("ada", "one") }
        launch { places.open("ada", "two") }
        runCurrent()
        assertEquals(emptySet(), stores.kept.keys)
        assertNull(places.now.value)

        locked.complete(Unit)
        runCurrent()
        assertEquals(2, stores.kept.size)
        assertEquals("one", places.now.value?.workspace)
    }
}
