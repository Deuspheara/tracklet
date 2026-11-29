package app.tavren.tracklet.feature.auth

import org.koin.dsl.module
import org.koin.plugin.module.dsl.viewModel

val authModule = module {
    viewModel<SignInViewModel>()
    viewModel<EntryViewModel>()
}
