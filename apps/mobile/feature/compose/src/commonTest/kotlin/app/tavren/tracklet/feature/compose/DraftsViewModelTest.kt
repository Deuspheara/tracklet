package app.tavren.tracklet.feature.compose

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.Drafts
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.Priority
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json

private class Kept : Drafts {
    val held = mutableMapOf<String, String>()

    override suspend fun <T> read(name: String, shape: KSerializer<T>): T? =
        held[name]?.let { Json.decodeFromString(shape, it) }

    override suspend fun <T> keep(name: String, shape: KSerializer<T>, draft: T?) {
        if (draft == null) held.remove(name) else held[name] = Json.encodeToString(shape, draft)
    }

    override suspend fun keepFile(id: String, bytes: ByteArray) = Unit

    override suspend fun file(id: String): ByteArray? = null

    override suspend fun dropFile(id: String) = Unit
}

@OptIn(ExperimentalCoroutinesApi::class)
class DraftsViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val drafts = Kept()
    private val kept = KeptDrafts(drafts, Announcements(), LinkInbox(), Shares())

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun draft(title: String) =
        KeptDraft(issue = Issue("", "", title, "team", "s", Priority.None), description = "")

    @Test
    fun noDraftMeansNothingIsShown() = runTest(dispatcher) {
        val model = DraftsViewModel(kept)
        assertNull(model.state.value.draft)
        assertEquals(false, model.state.value.loading)
    }

    @Test
    fun aDraftWithWordsIsShownAndCanBeDiscarded() = runTest(dispatcher) {
        kept.write(draft("Fix the login"))
        val model = DraftsViewModel(kept)
        assertEquals("Fix the login", model.state.value.draft?.issue?.title)
        model.discard()
        assertNull(model.state.value.draft)
        assertNull(kept.read())
    }

    @Test
    fun anEmptyDraftIsNotWorthShowing() = runTest(dispatcher) {
        kept.write(draft(""))
        assertNull(DraftsViewModel(kept).state.value.draft)
    }
}
