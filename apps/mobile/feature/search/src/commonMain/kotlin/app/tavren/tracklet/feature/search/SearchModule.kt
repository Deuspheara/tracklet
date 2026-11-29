package app.tavren.tracklet.feature.search

import org.koin.dsl.module
import org.koin.plugin.module.dsl.viewModel

val searchModule = module {
    viewModel<SearchViewModel>()
}
