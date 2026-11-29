package app.tavren.tracklet.network

import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig
import io.ktor.client.engine.okhttp.OkHttp

internal actual val appName = "android"

// OkHttp stores no cookies unless it is given a jar.
internal actual fun platformClient(config: HttpClientConfig<*>.() -> Unit): HttpClient = HttpClient(OkHttp, config)
