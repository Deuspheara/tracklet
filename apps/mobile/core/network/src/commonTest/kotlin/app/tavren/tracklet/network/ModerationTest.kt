package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.ReportReason
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest

class ModerationTest {
    private val asked = mutableListOf<String>()
    private var answer = ""

    private val api = KtorTrackletApi(
        AppInfo("1.4.0", "Pixel"),
        MockEngine { request ->
            val body = (request.body as? TextContent)?.text.orEmpty()
            asked += "${request.method.value} ${request.url.encodedPath} $body".trim()
            respond(answer, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
        },
        system = "android"
    ).apply { connect("http://server.test/") }

    @Test
    fun aReportSaysWhatWhyAndOnlyANoteThatSaysSomething() = runTest {
        api.report("w", "i", "c", ReportReason.Illegal, "  look  ", "k1")
        api.report("w", "i", null, ReportReason.Other, " ", "k2")

        assertEquals(
            listOf(
                """POST /api/web/workspaces/w/reports {"issue_id":"i","comment_id":"c",""" +
                    """"reason":"illegal","note":"look"}""",
                """POST /api/web/workspaces/w/reports {"issue_id":"i","reason":"other"}"""
            ),
            asked
        )
    }

    @Test
    fun peopleAreBlockedUnblockedAndListed() = runTest {
        api.setBlocked("w", "u", true, "k1")
        api.setBlocked("w", "u", false, "k2")
        answer = """[{"user_id":"u","name":"Grace","blocked_at":5}]"""

        assertEquals(listOf(BlockedPerson("u", "Grace")), api.blocks("w"))
        assertEquals(
            listOf(
                "PUT /api/web/workspaces/w/blocks/u",
                "DELETE /api/web/workspaces/w/blocks/u",
                "GET /api/web/workspaces/w/blocks"
            ),
            asked
        )
    }
}
