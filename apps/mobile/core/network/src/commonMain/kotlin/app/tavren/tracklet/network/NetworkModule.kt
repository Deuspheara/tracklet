package app.tavren.tracklet.network

import org.koin.dsl.module

val networkModule = module {
    single<TrackletApi> { KtorTrackletApi(get()) }
}
