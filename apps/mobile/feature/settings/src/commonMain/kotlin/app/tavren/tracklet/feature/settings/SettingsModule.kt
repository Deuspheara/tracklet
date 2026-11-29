package app.tavren.tracklet.feature.settings

import org.koin.dsl.module
import org.koin.plugin.module.dsl.viewModel

val settingsModule = module {
    viewModel<SettingsViewModel>()
}
