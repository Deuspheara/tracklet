package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.TrackletException
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlinx.coroutines.test.runTest

/** The phone erases what it kept on [Failure.SignedOut], so little may read as that. */
class SessionGoneTest {
    private val words = """{"error":"invalid or missing token"}"""

    private suspend fun failure(body: String, status: HttpStatusCode, type: String = "application/json"): Failure {
        val engine = MockEngine { respond(body, status, headersOf(HttpHeaders.ContentType, type)) }
        val api = KtorTrackletApi(AppInfo("1.4.0", "Pixel"), engine, system = "android")
        api.connect("http://server.test/")
        return assertFailsWith<TrackletException> { api.directory("w") }.failure
    }

    @Test
    fun theServersOwnWordsEndTheSession() = runTest {
        assertEquals(Failure.SignedOut, failure(words, HttpStatusCode.Unauthorized))
    }

    @Test
    fun a401FromSomethingInBetweenDoesNot() = runTest {
        val gate = HttpStatusCode.Unauthorized
        assertEquals(Failure.Unreachable, failure("<html>Sign in to the network</html>", gate, "text/html"))
        assertEquals(Failure.Unreachable, failure("""{"error":"Unauthorized"}""", gate))
        assertEquals(Failure.Unreachable, failure("""{"message":"invalid or missing token"}""", gate))
        assertEquals(Failure.Unreachable, failure("", gate, "text/plain"))
    }

    @Test
    fun noOtherStatusDoesWhateverItSays() = runTest {
        listOf(
            HttpStatusCode.OK,
            HttpStatusCode.Found,
            HttpStatusCode.Forbidden,
            HttpStatusCode.ProxyAuthenticationRequired,
            HttpStatusCode.InternalServerError,
            HttpStatusCode.BadGateway
        ).forEach { status ->
            assertNotEquals(Failure.SignedOut, failure(words, status), "$status")
        }
        // A captive portal's own page where an answer was expected.
        assertNotEquals(Failure.SignedOut, failure("<html>Welcome</html>", HttpStatusCode.OK, "text/html"))
    }

    @Test
    fun aRefusedPermissionIsSaidAndNothingMore() = runTest {
        assertEquals(
            Failure.Refused("not a member of this workspace"),
            failure("""{"error":"not a member of this workspace"}""", HttpStatusCode.Forbidden)
        )
    }
}
