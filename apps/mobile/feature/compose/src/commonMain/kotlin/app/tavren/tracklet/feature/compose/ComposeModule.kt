package app.tavren.tracklet.feature.compose

import org.koin.dsl.module
import org.koin.plugin.module.dsl.viewModel

val composeModule = module {
    factory { KeptDrafts(get(), get(), get(), get()) }
    viewModel<NewIssueViewModel>()
    viewModel<DraftsViewModel>()
}
