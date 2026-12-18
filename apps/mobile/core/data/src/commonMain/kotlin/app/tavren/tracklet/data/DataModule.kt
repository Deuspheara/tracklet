package app.tavren.tracklet.data

import app.tavren.tracklet.database.databaseModule
import app.tavren.tracklet.model.ReadableNames
import app.tavren.tracklet.network.networkModule
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import org.koin.dsl.bind
import org.koin.dsl.module

/** The repositories, with what they are made of: the app includes this and gives a `Vault` and [ReadableNames]. */
val dataModule = module {
    includes(networkModule, databaseModule)
    // Written out: clocks and scopes keep their own values.
    single { Places(get()) }
    single<SessionRepository> { DefaultSessionRepository(get(), get(), get()) }
    single { Signals() }
    single { Fetches(get(), get(), appScope(), get()) }
    single { Watched() }
    single { ChangeSender(get(), get(), get()) }
    single { Outbox(get(), get(), get(), get(), get(), appScope()) } bind Sync::class
    single { Shown(get(), get(), get(), get()) }
    single<Live> { DefaultLive(get(), get(), get(), get(), get(), get(), get(), appScope()) }
    single<DirectoryRepository> { DefaultDirectoryRepository(get(), get(), get(), get()) }
    single<IssueRepository> { DefaultIssueRepository(get(), get(), get(), get(), get(), get()) }
    single<InboxRepository> { DefaultInboxRepository(get(), get(), get(), get()) }
    single<IssueActions> { DefaultIssueActions(get(), get(), get(), get(), get()) }
    single<InsightsRepository> { DefaultInsightsRepository(get(), get(), get(), get()) }
    single<DashboardsRepository> { DefaultDashboardsRepository(get(), get(), get()) }
    single<CyclesRepository> { DefaultCyclesRepository(get(), get(), get()) }
    single<InitiativesRepository> { DefaultInitiativesRepository(get(), get(), get()) }
    single<DocumentsRepository> { DefaultDocumentsRepository(get(), get(), get()) }
    single<AgentRepository> { DefaultAgentRepository(get(), get(), get(), get()) }
    single { CsvFiles() }
    single<ImportRepository> { DefaultImportRepository(get(), get(), get()) }
    single<TriageRepository> { DefaultTriageRepository(get(), get(), get()) }
    single<ArchiveRepository> { DefaultArchiveRepository(get(), get(), get()) }
    single<ProjectsRepository> { DefaultProjectsRepository(get(), get(), get(), get()) }
    single<ModerationRepository> { DefaultModerationRepository(get(), get(), get(), get()) }
    single<TimelineRepository> { DefaultTimelineRepository(get(), get(), get(), get()) }
    single<Media> { DefaultMedia(get(), get(), get()) }
    single<BrowseRepository> { DefaultBrowseRepository(get(), get(), get(), get(), get()) }
    single<SettingsRepository> { DefaultSettingsRepository(get(), get(), get(), get(), get()) }
    single { Appearance(get()) }
    single { CrashSwitch(get(), get()) }
    single { PushDevice() }
    single<PushRepository> { DefaultPushRepository(get(), get(), get(), get(), get(), get(), appScope()) }
    single { Announcements() }
    single<Drafts> { DefaultDrafts(get()) }
    single { LinkInbox() }
    single { Shares() }
}

/** Work that goes on whatever screen is shown. */
private fun appScope() = CoroutineScope(SupervisorJob() + Dispatchers.Default)
