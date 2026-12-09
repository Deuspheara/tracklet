package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.NewCycle
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest

class CreatingTest {
    @Test
    fun aCycleAndWhatItIsForAreWrittenTogether() = runTest {
        var sent = ""
        val engine = MockEngine { request ->
            sent = (request.body as TextContent).text
            respond("{}", headers = headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val api = KtorTrackletApi(AppInfo("1.4.0", "Pixel"), engine, system = "android")
        api.connect("http://server.test/")

        api.createCycle("w", "c", NewCycle("t", 4, "Sprint", "Ship it", 100, 113), "key")

        assertEquals(
            """{"writes":[{"action":"insert","model":"cycle","id":"c","fields":""" +
                """{"team_id":"t","number":4,"name":"Sprint","starts_at":100,"ends_at":113}},""" +
                """{"action":"put","model":"cycle_note","fields":""" +
                """{"team_id":"t","cycle_id":"c","description":"Ship it"}}]}""",
            sent
        )
    }
}
