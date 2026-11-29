package app.tavren.tracklet.network

import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig
import io.ktor.client.engine.darwin.Darwin

internal actual val appName = "ios"

internal actual fun platformClient(config: HttpClientConfig<*>.() -> Unit): HttpClient = HttpClient(Darwin) {
    config()
    engine {
        // URLSession would otherwise keep the cookie on disk, outside the Keychain.
        configureSession {
            setHTTPCookieStorage(null)
            setHTTPShouldSetCookies(false)
        }
    }
}
