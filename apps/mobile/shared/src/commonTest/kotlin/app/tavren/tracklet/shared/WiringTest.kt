package app.tavren.tracklet.shared

import app.tavren.tracklet.data.Announcements
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.Live
import app.tavren.tracklet.data.Media
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.database.LocalStore
import app.tavren.tracklet.database.LocalStores
import app.tavren.tracklet.feature.auth.EntryViewModel
import app.tavren.tracklet.feature.auth.SignInViewModel
import app.tavren.tracklet.feature.browse.BrowseSection
import app.tavren.tracklet.feature.browse.BrowseViewModel
import app.tavren.tracklet.feature.compose.NewIssueViewModel
import app.tavren.tracklet.feature.inbox.InboxViewModel
import app.tavren.tracklet.feature.issues.list.IssueListViewModel
import app.tavren.tracklet.feature.issues.list.ListSubject
import app.tavren.tracklet.feature.issues.page.IssuePageViewModel
import app.tavren.tracklet.feature.issues.project.ProjectViewModel
import app.tavren.tracklet.feature.search.SearchViewModel
import app.tavren.tracklet.feature.settings.SettingsViewModel
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Vault
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertSame
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.koin.core.parameter.parametersOf
import org.koin.dsl.koinApplication
import org.koin.dsl.module

/** Every class the app asks Koin for can be made from the app's modules. */
@OptIn(ExperimentalCoroutinesApi::class)
class WiringTest {
    @BeforeTest
    fun main() = Dispatchers.setMain(StandardTestDispatcher())

    @AfterTest
    fun reset() = Dispatchers.resetMain()

    @Test
    fun everyScreensDependenciesResolve() {
        val platform = module {
            single { AppInfo("1.0", "Test phone") }
            single<Vault> {
                object : Vault {
                    override fun read(name: String): String? = null
                    override fun write(name: String, value: String?) = Unit
                }
            }
            // In place of the platform's, which needs a phone.
            single<LocalStores> {
                object : LocalStores {
                    override fun open(name: String): LocalStore = error("nothing is opened")
                    override suspend fun delete(name: String) = Unit
                }
            }
        }
        val app = koinApplication { modules(appModules + platform) }
        val koin = app.koin

        koin.get<SignInViewModel>()
        koin.get<EntryViewModel>()
        koin.get<IssueListViewModel> { parametersOf(ListSubject.Mine) }
        koin.get<BrowseViewModel> { parametersOf(BrowseSection.Projects) }
        koin.get<ProjectViewModel> { parametersOf("p") }
        koin.get<IssuePageViewModel> { parametersOf("ENG-1") }
        koin.get<NewIssueViewModel>()
        koin.get<InboxViewModel>()
        koin.get<SearchViewModel>()
        koin.get<SettingsViewModel>()
        koin.get<Sync>()
        koin.get<Live>()
        koin.get<DirectoryRepository>()
        koin.get<InboxRepository>()
        koin.get<Media>()
        koin.get<Announcements>()
        assertSame(koin.get<SessionRepository>(), koin.get<SessionRepository>())
        assertSame(koin.get<IssueRepository>(), koin.get<IssueRepository>())

        app.close()
    }
}
