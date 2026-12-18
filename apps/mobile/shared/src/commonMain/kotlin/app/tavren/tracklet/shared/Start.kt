package app.tavren.tracklet.shared

import app.tavren.tracklet.data.CrashSwitch
import app.tavren.tracklet.data.CsvFiles
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.Live
import app.tavren.tracklet.data.PickedCsv
import app.tavren.tracklet.data.PushRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.Shares
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.data.dataModule
import app.tavren.tracklet.feature.auth.authModule
import app.tavren.tracklet.feature.browse.browseModule
import app.tavren.tracklet.feature.compose.composeModule
import app.tavren.tracklet.feature.inbox.inboxModule
import app.tavren.tracklet.feature.issues.issuesModule
import app.tavren.tracklet.feature.search.searchModule
import app.tavren.tracklet.feature.settings.settingsModule
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.AppLink
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.model.SharedContent
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.shared.crash.CrashReports
import app.tavren.tracklet.shared.crash.follow
import app.tavren.tracklet.shared.crash.platformReporter
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch
import org.koin.core.context.startKoin
import org.koin.dsl.KoinAppDeclaration
import org.koin.dsl.module
import org.koin.mp.KoinPlatformTools

// What the data layer says in its own words, in the device's language.
internal val wordsModule = module { single { ReadableNames { SharedWords.deleteDeletedUser } } }

/** Everything the app is made of, but for what the platform gives. */
internal val appModules = listOf(
    wordsModule,
    dataModule,
    authModule,
    issuesModule,
    composeModule,
    inboxModule,
    searchModule,
    browseModule,
    settingsModule
)

/**
 * Wire the app together, once per process, and take up the kept session. Platforms give the place
 * secrets are kept and say what is installed, and add what else is theirs in `platform`.
 */
fun startTracklet(vault: Vault, info: AppInfo, platform: KoinAppDeclaration = {}) {
    if (KoinPlatformTools.defaultContext().getOrNull() != null) return
    val koin = startKoin {
        platform()
        modules(
            appModules + module {
                single<Vault> { vault }
                single { info }
            }
        )
    }.koin
    val app = MainScope()
    // First, so that what fails from here on is reported (docs/sentry.md); official builds only.
    info.reports?.let { build ->
        val switch: CrashSwitch = koin.get()
        follow(switch, build, CrashReports(switch, vault), platformReporter(), app)
    }
    val session: SessionRepository = koin.get()
    val links: LinkInbox = koin.get()
    app.launch { session.restore() }
    koin.get<Sync>().start()
    koin.get<PushRepository>().start()
    koin.get<Live>().start()
    val shares: Shares = koin.get()
    app.launch { forgetAtSignOut(session.state, shares) }
    // A sign-in link means nothing to someone signed in, and must not wait for the next sign-out.
    app.launch {
        combine(session.state, links.link) { state, link -> link.takeIf { state is SessionState.SignedIn } }
            .collect { if (it is AppLink.SignIn) links.done(it) }
    }
}

/** What was shared with someone who then logs out is not kept for whoever signs in next. */
internal suspend fun forgetAtSignOut(states: Flow<SessionState>, shares: Shares) {
    var signedIn = false
    states.collect { state ->
        // Signed out from the start, as when sharing opens the app, forgets nothing.
        if (state == SessionState.SignedOut && signedIn) shares.take()
        if (state != SessionState.Restoring) signedIn = state is SessionState.SignedIn
    }
}

/** The platform says here whether the app is in front, where it follows the server's changes. */
fun appInFront(inFront: Boolean) = KoinPlatformTools.defaultContext().get().get<Live>().inFront(inFront)

/** Take an address the system handed to the app. False when it is not one of the app's. */
fun openLink(address: String): Boolean = KoinPlatformTools.defaultContext().get().get<LinkInbox>().open(address)

/** Whether `address` names a page, so that the shell can show where it opens. */
fun isPageLink(address: String): Boolean = AppLink.parse(address) is AppLink.Page

/** Take what another app shared; the shell then opens the new issue sheet, which takes it up. */

/** The import page asks for a file: the window opens its picker. */
fun csvAsks(): Flow<Unit> = KoinPlatformTools.defaultContext().get().get<CsvFiles>().asks

/** A file the picker gave, to the import page. */
fun csvPicked(name: String, text: String) =
    KoinPlatformTools.defaultContext().get().get<CsvFiles>().deliver(PickedCsv(name, text))

fun receiveShared(content: SharedContent) = KoinPlatformTools.defaultContext().get().get<Shares>().receive(content)
