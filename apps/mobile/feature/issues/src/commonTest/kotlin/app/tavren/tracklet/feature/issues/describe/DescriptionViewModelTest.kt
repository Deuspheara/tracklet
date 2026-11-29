package app.tavren.tracklet.feature.issues.describe

import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.feature.issues.FakeDrafts
import app.tavren.tracklet.feature.issues.FakeIssues
import app.tavren.tracklet.feature.issues.issue
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.IssueDetail
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.model.paragraphs
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class DescriptionViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val issues = FakeIssues()
    private val drafts = FakeDrafts()

    private val written = listOf(
        Line(LineKind.Heading2, listOf(Span("Why"))),
        Line(LineKind.Paragraph, listOf(Span("Because "), Span("it matters", bold = true)))
    )

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(DescriptionViewModel) -> Unit) = runTest(dispatcher) {
        issues.pages.value = mapOf("1" to IssueDetail(issue("1", "todo"), Description(written, "v1")))
        val model = DescriptionViewModel("1", issues, drafts, FakeDirectory())
        model.open()
        advanceUntilIdle()
        body(model)
    }

    @Test
    fun theTextOpensAsItIsTypedAndSavesWhatKeptItsLook() = test { model ->
        assertEquals("## Why\nBecause it matters", model.state.value.text)

        model.type("## Why now\nBecause it matters")
        model.save()
        advanceUntilIdle()

        val (lines, base) = issues.described.single()
        assertEquals("v1", base)
        assertEquals(written[1], lines[1])
        assertEquals("Why now", lines[0].text)
        assertTrue(model.state.value.done)
        assertTrue(drafts.kept.isEmpty())
    }

    @Test
    fun savingWhatWasNotChangedAsksNothing() = test { model ->
        model.save()
        advanceUntilIdle()

        assertEquals(emptyList(), issues.described)
        assertTrue(model.state.value.done)
    }

    @Test
    fun whatIsWrittenIsKeptWhenLeavingAndComesBack() = test { model ->
        model.type("half a thought")
        model.close()
        advanceUntilIdle()
        model.open()
        advanceUntilIdle()

        assertEquals("half a thought", model.state.value.text)
        assertTrue(model.state.value.restored)
        assertNull(model.state.value.theirs)
        model.discard()
        advanceUntilIdle()
        assertTrue(drafts.kept.isEmpty())
    }

    @Test
    fun aSaveThatCannotBeMadeKeepsTheWords() = test { model ->
        issues.failure = Failure.Unreachable
        model.type("offline words")
        model.save()
        advanceUntilIdle()

        assertEquals(Failure.Unreachable, model.state.value.failure)
        assertEquals("offline words", model.state.value.text)
        assertEquals(1, drafts.kept.size)
    }

    @Test
    fun aConflictKeepsTheWordsAndCanReplaceTheirs() = test { model ->
        val theirs = Description(paragraphs("someone else's"), "v2")
        issues.conflict = Failure.Conflict(theirs)
        model.type("## Why\nBecause it matters\nmine")
        model.save()
        advanceUntilIdle()

        assertEquals(theirs, model.state.value.theirs)
        assertEquals("## Why\nBecause it matters\nmine", model.state.value.text)
        issues.conflict = null
        model.replaceTheirs()
        advanceUntilIdle()

        val (lines, base) = issues.described.single()
        assertEquals("v2", base)
        // The look of what was not retyped survives the conflict.
        assertEquals(written, lines.take(2))
        assertTrue(model.state.value.done)
    }

    @Test
    fun theirsCanBeTakenInstead() = test { model ->
        val theirs = Description(paragraphs("someone else's"), "v2")
        issues.conflict = Failure.Conflict(theirs)
        model.type("mine")
        model.save()
        advanceUntilIdle()

        model.takeTheirs()
        advanceUntilIdle()

        assertEquals("someone else's", model.state.value.text)
        assertNull(model.state.value.theirs)
        assertTrue(drafts.kept.isEmpty())
    }

    @Test
    fun aDraftOfAnOlderTextIsAConflictAtOnce() = test { model ->
        model.type("written before")
        model.close()
        advanceUntilIdle()
        issues.pages.value = mapOf(
            "1" to IssueDetail(issue("1", "todo"), Description(paragraphs("newer"), "v3"))
        )

        model.open()
        advanceUntilIdle()

        assertEquals("written before", model.state.value.text)
        assertEquals("v3", model.state.value.theirs?.version)
    }
}
