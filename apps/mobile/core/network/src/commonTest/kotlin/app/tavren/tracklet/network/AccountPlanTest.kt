package app.tavren.tracklet.network

import app.tavren.tracklet.model.AccountPlan
import app.tavren.tracklet.model.AppInfo
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.headersOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.test.runTest

class AccountPlanTest {
    private val asked = mutableListOf<String>()

    private fun answering(body: String): TrackletApi {
        val engine = MockEngine { request ->
            asked += request.url.toString()
            respond(body, headers = headersOf(HttpHeaders.ContentType, "application/json"))
        }
        return KtorTrackletApi(AppInfo("1.4.0", "Pixel"), engine, system = "android").apply {
            connect("http://server.test/")
        }
    }

    @Test
    fun thePlanIsReadFromOutsideTheWebApi() = runTest {
        val api = answering(
            """{"enabled":true,"plan":true,"seat":false,"seat_workspace_id":null,"member_since":5,
                "credits_left":380,"monthly_credits":400,"storage_used_bytes":7,"storage_limit_bytes":9}"""
        )

        val read = api.accountPlan()

        assertEquals(listOf("http://server.test/me/billing"), asked)
        assertEquals(AccountPlan(AccountPlan.Tier.Individual, 380, 400, 7, 9), read)
    }

    @Test
    fun aServerThatLimitsNothingHasNoPlanToShow() = runTest {
        val api = answering(
            """{"enabled":false,"plan":false,"credits_left":0,"monthly_credits":0,"storage_used_bytes":0}"""
        )

        assertNull(api.accountPlan())
    }
}
