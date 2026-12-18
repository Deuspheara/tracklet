package app.tavren.tracklet.data

import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.InsightMeasure
import app.tavren.tracklet.model.Insights
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.network.TrackletApi

/** Figures about a list's issues. The server makes them from all the issues, not from the pages kept here. */
interface InsightsRepository {
    suspend fun insights(query: IssueQuery, measure: InsightMeasure, by: Grouping, segment: Grouping?): Insights
}

class DefaultInsightsRepository(
    private val api: TrackletApi,
    private val places: Places,
    private val fetches: Fetches,
    private val readable: ReadableNames = ReadableNames()
) : InsightsRepository {
    override suspend fun insights(
        query: IssueQuery,
        measure: InsightMeasure,
        by: Grouping,
        segment: Grouping?
    ): Insights {
        val place = places.require()
        val read = fetches.owned { api.insights(place.workspace, query, measure, by, segment) }
        return readable.insights(read, by, segment)
    }
}
