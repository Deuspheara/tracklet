package app.tavren.tracklet.network

import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig

/** This phone's system as the server names it. */
internal expect val appName: String

/** A client on the platform's engine, which keeps no cookies of its own. */
internal expect fun platformClient(config: HttpClientConfig<*>.() -> Unit): HttpClient
