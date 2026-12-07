package app.tavren.tracklet.data

import app.tavren.tracklet.model.ImportColumn
import app.tavren.tracklet.model.ImportReport
import app.tavren.tracklet.network.TrackletApi
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** Filing the rows of a CSV file as issues. */
interface ImportRepository {
    /** What would be filed from `csv` in `team`, with `columns` where the person fixed them. */
    suspend fun plan(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport

    /** File the rows. */
    suspend fun run(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport

    /** Delete the issues an import made. */
    suspend fun undo(issueIds: List<String>)
}

@OptIn(ExperimentalUuidApi::class)
class DefaultImportRepository(private val api: TrackletApi, private val places: Places, private val fetches: Fetches) :
    ImportRepository {
    override suspend fun plan(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport =
        file(team, csv, columns, dryRun = true)

    override suspend fun run(team: String, csv: String, columns: List<ImportColumn?>?): ImportReport =
        file(team, csv, columns, dryRun = false)

    private suspend fun file(team: String, csv: String, columns: List<ImportColumn?>?, dryRun: Boolean): ImportReport {
        val place = places.require()
        return fetches.owned { api.importIssues(place.workspace, team, csv, columns, dryRun, Uuid.random().toString()) }
    }

    override suspend fun undo(issueIds: List<String>) {
        val place = places.require()
        issueIds.forEach { id ->
            fetches.owned { api.setTrashed(place.workspace, id, true, Uuid.random().toString()) }
        }
    }
}
