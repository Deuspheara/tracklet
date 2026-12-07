package app.tavren.tracklet.feature.issues.csvimport

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.CsvFiles
import app.tavren.tracklet.data.ImportRepository
import app.tavren.tracklet.data.PickedCsv
import app.tavren.tracklet.feature.issues.FakeDirectory
import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportReport
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

private class FakeImport : ImportRepository {
    val planned = mutableListOf<List<ImportColumn?>?>()
    val run = mutableListOf<List<ImportColumn?>?>()
    val undone = mutableListOf<List<String>>()

    private fun report(columns: List<ImportColumn?>?, made: List<String>) = ImportReport(
        headers = listOf("Name", "Notes"),
        columns = columns ?: listOf(ImportColumn.Title, null),
        rows = 3,
        ready = 3,
        preview = listOf("A", "B"),
        problems = emptyList(),
        newLabels = emptyList(),
        created = made
    )

    override suspend fun plan(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport {
        planned += columns
        return report(columns, emptyList())
    }

    override suspend fun run(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport {
        run += columns
        return report(columns, listOf("i1", "i2", "i3"))
    }

    override suspend fun undo(issueIds: List<String>) {
        undone += issueIds
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class ImportViewModelTest {
    private val dispatcher = UnconfinedTestDispatcher()
    private val importer = FakeImport()
    private val files = CsvFiles()

    @BeforeTest
    fun main() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    private fun test(body: suspend TestScope.(ImportViewModel) -> Unit) = runTest(dispatcher) {
        body(ImportViewModel(importer, FakeDirectory(), files, Announcements()))
    }

    @Test
    fun aFileChosenIsReadAndItsColumnsShown() = test { model ->
        assertEquals(ImportStage.Pick, model.state.value.stage)
        files.deliver(PickedCsv("issues.csv", "Name,Notes\nA,x"))
        assertEquals(ImportStage.Mapping, model.state.value.stage)
        assertEquals(listOf(ImportColumn.Title, null), model.state.value.columns)
        assertTrue(model.state.value.canRun)
    }

    @Test
    fun aColumnGoesToOneHeaderOnly() = test { model ->
        files.deliver(PickedCsv("issues.csv", "x"))
        model.setColumn(1, ImportColumn.Title)
        assertEquals(listOf(null, ImportColumn.Title), model.state.value.columns)
        assertEquals(listOf(null, ImportColumn.Title), importer.planned.last())
    }

    @Test
    fun withoutATitleNothingIsRun() = test { model ->
        files.deliver(PickedCsv("issues.csv", "x"))
        model.setColumn(0, null)
        assertEquals(false, model.state.value.canRun)
        model.run()
        assertTrue(importer.run.isEmpty())
    }

    @Test
    fun runningFilesTheRowsAndTheyCanBeUndone() = test { model ->
        files.deliver(PickedCsv("issues.csv", "x"))
        model.run()
        assertEquals(ImportStage.Done, model.state.value.stage)
        assertEquals(3, model.state.value.report?.created?.size)
        model.undo()
        assertEquals(listOf(listOf("i1", "i2", "i3")), importer.undone)
        assertTrue(model.state.value.undone)
    }

    @Test
    fun againGoesBackToChoosingAFile() = test { model ->
        files.deliver(PickedCsv("issues.csv", "x"))
        model.again()
        assertEquals(ImportStage.Pick, model.state.value.stage)
        assertEquals("team", model.state.value.team)
    }
}
