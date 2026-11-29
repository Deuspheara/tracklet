package app.tavren.tracklet.shared

import app.tavren.tracklet.data.BrowseRepository
import app.tavren.tracklet.data.DirectoryRepository
import app.tavren.tracklet.data.InboxRepository
import app.tavren.tracklet.data.IssueActions
import app.tavren.tracklet.data.IssueRepository
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.data.SettingsRepository
import app.tavren.tracklet.data.Sync
import app.tavren.tracklet.model.AppInfo
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.IssueEdit
import app.tavren.tracklet.model.IssueQuery
import app.tavren.tracklet.model.NewIssue
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.model.Vault
import app.tavren.tracklet.model.paragraphs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Duration.Companion.seconds
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.toKString
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.koin.dsl.koinApplication
import org.koin.dsl.module
import platform.posix.getenv

/** The seeded owner of the development workspace (`just seed`). */
private const val EMAIL = "ada0@demo.test"

private class MemoryVault : Vault {
    private val held = mutableMapOf<String, String>()
    override fun read(name: String): String? = held[name]
    override fun write(name: String, value: String?) {
        if (value == null) held.remove(name) else held[name] = value
    }
}

private suspend fun <T> Flow<T>.until(met: (T) -> Boolean): T = withTimeout(30.seconds) { first(met) }

/**
 * The main journeys through the whole app below its screens, against a real server and the real
 * database: signing in, reading, filing, changing, answering and leaving. The screens themselves
 * are held by the screenshot tests.
 *
 * Runs when `TRACKLET_E2E` names a server with the development data and `DEV_AUTH=1`
 * (`just mobile-e2e`); otherwise it says it was skipped.
 */
class JourneysTest {
    @OptIn(ExperimentalForeignApi::class)
    private val server = getenv("TRACKLET_E2E")?.toKString().orEmpty()

    @Test
    fun theMainJourneysWorkAgainstAServer() = runBlocking {
        if (server.isEmpty()) {
            println("JourneysTest skipped: TRACKLET_E2E names no server")
            return@runBlocking
        }
        val app = koinApplication {
            modules(
                appModules + module {
                    single<Vault> { MemoryVault() }
                    single { AppInfo("0.0.0", "Journeys test") }
                }
            )
        }
        val koin = app.koin
        val session: SessionRepository = koin.get()
        val issues: IssueRepository = koin.get()
        val sync: Sync = koin.get()
        sync.start()

        // Signing in.
        session.restore()
        session.devSignIn(server, EMAIL)
        val here = session.state.value as SessionState.SignedIn
        val names = koin.get<DirectoryRepository>().directory.until { it != null }!!
        val team = names.myTeams.first()

        // My issues.
        val mine = IssueQuery(assignee = here.account.id)
        issues.refresh(mine, force = true)
        assertTrue(issues.list(mine).until { it.loaded }.issues.isNotEmpty(), "the seeded owner has issues")

        // Filing an issue, assigned to oneself.
        val title = "Journey ${Clock.System.now().toEpochMilliseconds()}"
        val id = issues.create(NewIssue(teamId = team.id, title = title, assigneeId = here.account.id))
        sync.waiting.until { it == 0 }
        assertTrue(issues.search(title).any { it.id == id }, "the server finds what was filed")

        // Reading it, commenting and finishing it.
        issues.refreshDetail(id, force = true)
        val done = team.states.first { it.kind == StateKind.Done }
        issues.comment(id, paragraphs("From the journey"))
        issues.edit(id, IssueEdit.State(done.id))
        sync.waiting.until { it == 0 }
        issues.refreshDetail(id, force = true)
        val page = issues.detail(id).until { it != null }!!
        assertEquals(done.id, page.issue.stateId)
        assertEquals(
            listOf("From the journey"),
            page.comments.map { comment ->
                comment.lines.joinToString { it.text }
            }
        )

        // The inbox and what the switcher leads to.
        val inbox: InboxRepository = koin.get()
        inbox.refresh(force = true)
        assertTrue(inbox.inbox.until { it != null } != null)
        val browse: BrowseRepository = koin.get()
        browse.refreshProjects(force = true)
        browse.refreshViews(force = true)
        val kept = browse.projects.until { it != null }!!.first()

        // A project is kept at hand and given the bar's place, and the server remembers both.
        val star = Favorite(FavoriteKind.Project, kept.id, kept.name)
        browse.refreshFavorites(force = true)
        if (browse.favorites.first().none { it.id == kept.id }) browse.toggleFavorite(star)
        browse.pin(kept.id)
        sync.waiting.until { it == 0 }
        browse.refreshFavorites(force = true)
        assertTrue(browse.favorites.until { all -> all.any { it.id == kept.id } }.isNotEmpty())
        assertEquals(kept.id, browse.pinned.until { it != null })
        browse.toggleFavorite(star)
        browse.pin(null)
        sync.waiting.until { it == 0 }
        browse.refreshFavorites(force = true)
        assertEquals(null, browse.pinned.until { it == null })
        assertTrue(browse.favorites.first().none { it.id == kept.id })

        // Settings.
        val settings: SettingsRepository = koin.get()
        settings.refreshMail(force = true)
        assertTrue(settings.devices().any { it.current && it.name == "Journeys test" })

        // Putting the test's issue away, and leaving.
        koin.get<IssueActions>().trash(id, true)
        sync.waiting.until { it == 0 }
        session.signOut()
        assertEquals(SessionState.SignedOut, session.state.value)
        app.close()
    }
}
