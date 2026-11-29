package app.tavren.tracklet.feature.inbox

import org.koin.dsl.module
import org.koin.plugin.module.dsl.viewModel

val inboxModule = module {
    viewModel<InboxViewModel>()
}
