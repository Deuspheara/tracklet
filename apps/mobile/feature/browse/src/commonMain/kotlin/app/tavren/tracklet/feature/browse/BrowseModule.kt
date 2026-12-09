package app.tavren.tracklet.feature.browse

import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val browseModule = module {
    // Each list is told which it is.
    viewModel { (section: BrowseSection) -> BrowseViewModel(section, get(), get(), get()) }
}
