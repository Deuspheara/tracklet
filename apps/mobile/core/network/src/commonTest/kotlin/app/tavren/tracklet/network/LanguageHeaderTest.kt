package app.tavren.tracklet.network

import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.deviceLanguages
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest

class LanguageHeaderTest {
    @Test
    fun aRequestSaysTheDevicesLanguages() = runTest {
        var said: String? = null
        val engine = MockEngine { request ->
            said = request.headers[HttpHeaders.AcceptLanguage]
            respond("", HttpStatusCode.NotFound)
        }
        val api = KtorTrackletApi(AppInfo("1.4.0", "Pixel"), engine, system = "android")
        api.connect("http://server.test/")
        runCatching { api.directory("w") }

        assertEquals(deviceLanguages().joinToString(", "), said)
    }
}
