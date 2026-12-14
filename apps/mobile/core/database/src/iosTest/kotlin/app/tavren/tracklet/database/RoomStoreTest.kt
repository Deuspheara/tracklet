package app.tavren.tracklet.database

import androidx.room3.Room
import app.tavren.tracklet.model.Change
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.IssuePage
import app.tavren.tracklet.model.PendingChange
import app.tavren.tracklet.model.Priority
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking

/** [RoomStore] over a real SQLite, on the iOS simulator. */
class RoomStoreTest {
    private val store = Room.inMemoryDatabaseBuilder<TrackletDatabase>().store()

    @AfterTest
    fun close() = runBlocking { store.close() }

    private fun issue(id: String, title: String = "Issue $id", updated: Long = 0) =
        Issue(id, "ENG-$id", title, "team", "todo", Priority.Low, updatedAt = updated)

    private fun page(vararg issues: Issue, next: String? = null) =
        IssuePage(issues.toList(), listOf(IssueGroup("Todo", listOf("todo"), issues.size)), issues.size, next)

    @Test
    fun pagesAddUpAndTheFirstPageReplacesThem() = runBlocking {
        assertNull(store.list("mine").first())
        store.saveList("mine", page(issue("1"), issue("2"), next = "more"), first = true, at = 10)
        store.saveList("mine", page(issue("2"), issue("3")), first = false, at = 20)

        val all = store.list("mine").first()!!
        assertEquals(listOf("1", "2", "3"), all.issues.map { it.id })
        assertNull(all.nextCursor)
        assertEquals(20, store.keptAt(Kept.list("mine")))

        store.saveList("mine", page(issue("3")), first = true, at = 30)
        assertEquals(listOf("3"), store.list("mine").first()!!.issues.map { it.id })
    }

    @Test
    fun aListLongerThanOneQuestionKeepsItsOrder() = runBlocking {
        val many = (1..2_500).map { issue("$it") }.reversed()
        store.saveList("all", page(*many.toTypedArray()), first = true, at = 0)

        assertEquals(many.map { it.id }, store.list("all").first()!!.issues.map { it.id })
    }

    @Test
    fun anIssueChangedAnywhereReadsTheSameEverywhere() = runBlocking {
        store.saveList("mine", page(issue("1")), first = true, at = 0)
        store.saveDetail(IssueDetail(issue("1")), at = 0)

        store.saveIssues(listOf(issue("1", title = "Renamed")))

        assertEquals("Renamed", store.list("mine").first()!!.issues.single().title)
        assertEquals("Renamed", store.detail("ENG-1").first()!!.issue.title)
        assertEquals("Renamed", store.issue("1").first()!!.title)
    }

    @Test
    fun whatIsOutdatedStaysButCountsAsOld() = runBlocking {
        store.saveList("mine", page(issue("1")), first = true, at = 10)
        store.saveList("theirs", page(issue("2")), first = true, at = 10)
        store.saveDetail(IssueDetail(issue("1")), at = 10)
        store.saveDetail(IssueDetail(issue("2")), at = 10)

        store.outdate(Kept.LISTS)
        store.outdate(Kept.detail("2"))

        assertEquals(
            listOf<Long?>(0, 0, 10, 0),
            listOf(Kept.list("mine"), Kept.list("theirs"), Kept.detail("1"), Kept.detail("2")).map { store.keptAt(it) }
        )
        assertEquals(listOf("1"), store.list("mine").first()!!.issues.map { it.id })
    }

    @Test
    fun aForgottenIssueLeavesEveryList() = runBlocking {
        store.saveList("mine", page(issue("1"), issue("2")), first = true, at = 10)
        store.saveDetail(IssueDetail(issue("1")), at = 10)

        store.forget(listOf("1"))

        assertEquals(listOf("2"), store.list("mine").first()!!.issues.map { it.id })
        assertNull(store.detail("1").first())
        assertNull(store.keptAt(Kept.detail("1")))
    }

    @Test
    fun anIssuePutAwayLeavesEveryListButIsStillKnown() = runBlocking {
        store.saveList("mine", page(issue("1"), issue("2")), first = true, at = 10)

        store.unlist("1")

        assertEquals(listOf("2"), store.list("mine").first()!!.issues.map { it.id })
        assertEquals("Issue 1", store.issue("1").first()!!.title)
    }

    @Test
    fun aRefreshedFirstPageKeepsWhatWasReadBeyondIt() = runBlocking {
        store.saveList("mine", page(issue("1"), issue("2"), next = "p2"), first = true, at = 0)
        store.saveList("mine", page(issue("3"), issue("4"), next = "p3"), first = false, at = 0)

        // A new issue on top pushes the second out of the first page.
        store.saveList("mine", page(issue("9"), issue("1"), next = "p2b"), first = true, at = 1, keepRest = true)

        val kept = store.list("mine").first()!!
        assertEquals(listOf("9", "1", "2", "3", "4"), kept.issues.map { it.id })
        assertEquals("p3", kept.nextCursor)
    }

    @Test
    fun aRefreshThatBringsNothingNewSaysNothing() = runBlocking {
        store.saveList("mine", page(issue("1")), first = true, at = 0)
        val seen = Channel<List<String>>(Channel.UNLIMITED)
        val watching = launch { store.list("mine").collect { list -> seen.send(list!!.issues.map { it.title }) } }

        assertEquals(listOf("Issue 1"), seen.receive())
        store.saveList("mine", page(issue("1")), first = true, at = 1)
        store.saveIssues(listOf(issue("1", title = "Renamed")))

        // The next thing heard is the change: the same page read again was not passed on.
        assertEquals(listOf("Renamed"), seen.receive())
        watching.cancel()
    }

    @Test
    fun aListThatIsWatchedFollowsEachRowsChanges() = runBlocking {
        store.saveList("mine", page(issue("1"), issue("2")), first = true, at = 0)
        val titles = store.list("mine").map { list -> list!!.issues.map { it.title } }
        val seen = Channel<List<String>>(Channel.UNLIMITED)
        val watching = launch { titles.distinctUntilChanged().collect(seen::send) }

        assertEquals(listOf("Issue 1", "Issue 2"), seen.receive())
        store.saveIssues(listOf(issue("2", title = "Renamed")))
        assertEquals(listOf("Issue 1", "Renamed"), seen.receive())
        watching.cancel()
    }

    @Test
    fun theLogsPointIsKept() = runBlocking {
        assertNull(store.cursor())
        store.saveCursor(5)
        store.saveCursor(9)

        assertEquals(9, store.cursor())
    }

    @Test
    fun searchTakesWhatIsTypedLiterally() = runBlocking {
        store.saveIssues(listOf(issue("1", "100% done", updated = 1), issue("2", "100 done", updated = 2)))

        assertEquals(listOf("1"), store.search("100%").map { it.id })
        assertEquals(listOf("2", "1"), store.search("done").map { it.id })
        assertEquals(listOf("1"), store.search("eng-1").map { it.id })
    }

    @Test
    fun changesWaitInTheOrderTheyWereMade() = runBlocking {
        val changes = listOf("b", "a", "c").map {
            PendingChange(it, Change.EditIssue("1", IssueEdit.Title(it)), 0)
        }
        changes.forEach { store.add(it) }
        store.remove("a")

        assertEquals(listOf(changes[0], changes[2]), store.pending().first())
    }
}
