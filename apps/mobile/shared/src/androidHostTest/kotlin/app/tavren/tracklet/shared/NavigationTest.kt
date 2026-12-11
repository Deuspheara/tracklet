package app.tavren.tracklet.shared

import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import app.tavren.tracklet.data.LinkInbox
import app.tavren.tracklet.data.PendingSignIn
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.model.Favorite
import app.tavren.tracklet.model.FavoriteKind
import app.tavren.tracklet.model.SignInOptions
import app.tavren.tracklet.presentation.layout.FormFactor
import app.tavren.tracklet.presentation.layout.Pane
import app.tavren.tracklet.presentation.layout.paneLayout
import app.tavren.tracklet.testing.ScreenshotSuite
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.flow.MutableStateFlow
import org.koin.compose.KoinApplication
import org.koin.dsl.koinConfiguration
import org.koin.dsl.module

/** Each tab's stack: what opens, what goes back, where it starts, what links do to it. */
@OptIn(ExperimentalTestApi::class)
class NavigationTest : ScreenshotSuite() {
    @Test
    fun aPageIsOpenedOnceAndTheTabsButtonGoesBackToItsStart() = runComposeUiTest {
        lateinit var stack: TabStack
        setContent { stack = rememberTabStack(AppTab.Inbox) }
        waitForIdle()

        assertTrue(stack.atRoot)
        stack.open("ENG-1")
        stack.open("ENG-1")
        stack.open("ENG-2")

        assertFalse(stack.atRoot)
        assertEquals(listOf("Issue:ENG-1", "Issue:ENG-2"), stack.pages)
        stack.popToRoot()
        assertTrue(stack.atRoot)
        assertEquals(emptyList(), stack.pages)
    }

    @Test
    fun onlyAListSharesTheWindowWithAnIssue() {
        val tablet = paneLayout(1280f, FormFactor.Touch)

        assertTrue(tablet.splits(AppTab.MyIssues))
        assertTrue(tablet.splits(AppTab.Inbox))
        assertFalse(tablet.splits(AppTab.Timeline))
        assertFalse(tablet.splits(AppTab.Documents))
        assertFalse(paneLayout(800f, FormFactor.Touch).splits(AppTab.MyIssues))
        assertTrue(paneLayout(1280f, FormFactor.Laptop).splits(AppTab.Inbox))
        assertFalse(paneLayout(1280f, FormFactor.Laptop).splits(AppTab.MyIssues))
    }

    @Test
    fun theBarStaysUnderListsAndLeavesForAnIssue() = runComposeUiTest {
        lateinit var stack: TabStack
        setContent { stack = rememberTabStack(AppTab.Projects) }
        waitForIdle()

        stack.open(Favorite(FavoriteKind.Project, "p", "Atlas"))
        assertFalse(stack.atRoot)
        assertTrue(stack.showsBar)

        stack.open("ENG-1")
        assertFalse(stack.showsBar)

        stack.back()
        assertTrue(stack.showsBar)
        assertEquals(listOf("Project:p"), stack.pages)
    }

    @Test
    fun aRowOfTheSidebarOpensItsPageAloneAndSaysWhereThePersonIs() = runComposeUiTest {
        lateinit var stack: TabStack
        setContent { stack = rememberTabStack(AppTab.Teams) }
        waitForIdle()

        assertEquals(Here(AppTab.Teams), stack.here())
        stack.open(Favorite(FavoriteKind.Team, "t1", "Engineering"))
        stack.open("ENG-1")
        stack.show(Favorite(FavoriteKind.Team, "t2", "Design"))

        assertEquals(listOf("Team:t2"), stack.pages)
        assertEquals(Here(AppTab.Teams, FavoriteKind.Team, "t2"), stack.here())
    }

    @Test
    fun theRailHasEveryPlaceAndThePinnedProjectOnlyOncePinned() {
        assertEquals(AppTab.entries - AppTab.Pinned, railTabs(pinned = false))
        assertEquals(AppTab.entries, railTabs(pinned = true))
    }

    @Test
    fun aTeamsInitialIsKeptOffTheWindowsShade() {
        val blue = "#5e6ad2"
        assertTrue(
            teamInk(blue, "Engineering", dark = true).luminance() >
                teamInk(blue, "Engineering", dark = false).luminance()
        )
        // Without a colour of its own, the name gives one, the same each time.
        assertEquals(teamInk(null, "Operations", dark = false), teamInk(null, "Operations", dark = false))
    }

    @Test
    fun besideAListAnIssueChosenInItTakesTheDetailsPlace() = runComposeUiTest {
        lateinit var stack: TabStack
        setContent { stack = rememberTabStack(AppTab.Teams) }
        waitForIdle()

        stack.open(Favorite(FavoriteKind.Team, "t1", "Engineering"), Pane.List)
        stack.open("ENG-1", Pane.List)
        stack.open("ENG-2", Pane.Detail)
        stack.split = true
        stack.open("ENG-3", Pane.List)
        assertEquals(listOf("Team:t1", "Issue:ENG-3"), stack.pages)

        // One pane at a time, as on a phone: everything goes over what is shown.
        stack.split = false
        stack.open("ENG-4", Pane.List)
        assertEquals(listOf("Team:t1", "Issue:ENG-3", "Issue:ENG-4"), stack.pages)
    }

    @Test
    fun aStackStartsWhereItIsToldTo() = runComposeUiTest {
        lateinit var stack: TabStack
        // What an older version kept has no kind: it is an issue.
        setContent { stack = rememberTabStack(AppTab.Search, listOf("ENG-3", "Team:t", "Issue:ENG-4")) }
        waitForIdle()

        assertEquals(listOf("Issue:ENG-3", "Team:t", "Issue:ENG-4"), stack.pages)
    }

    @Test
    fun aLinkOpensItsIssueOnTheStackThatFollows() = runComposeUiTest {
        val links = LinkInbox()
        var shown = 0
        lateinit var stack: TabStack
        setContent {
            val parts = module {
                single { links }
                single<SessionRepository> { SignedOut }
            }
            KoinApplication(koinConfiguration { modules(parts) }) {
                stack = rememberTabStack(AppTab.MyIssues)
                FollowPageLinks(stack) { shown += 1 }
            }
        }
        waitForIdle()

        links.open("tracklet://issue/ENG-7")
        waitForIdle()

        assertEquals(listOf("Issue:ENG-7"), stack.pages)
        assertEquals(1, shown)
        assertNull(links.link.value)

        links.open("tracklet://project/01a2142a-ae52-71dd-aaf1-d50e2523821d")
        waitForIdle()

        assertEquals("Project:01a2142a-ae52-71dd-aaf1-d50e2523821d", stack.pages.last())
        assertEquals(2, shown)
    }
}

/** Nobody signed in: links open where they are. */
private object SignedOut : SessionRepository {
    override val state = MutableStateFlow<SessionState>(SessionState.SignedOut)
    override val updateRequired = MutableStateFlow(false)
    override val server = ""

    override fun pending(): PendingSignIn? = null
    override suspend fun restore() = Unit
    override suspend fun check() = Unit
    override suspend fun switchTo(workspace: String) = Unit
    override suspend fun options(server: String): SignInOptions = error("not used")
    override suspend fun requestCode(server: String, email: String) = Unit
    override suspend fun verifyCode(server: String, email: String, code: String) = Unit
    override suspend fun linkOwner(server: String, token: String): String = error("not used")
    override suspend fun followLink(server: String, token: String) = Unit
    override suspend fun devSignIn(server: String, email: String) = Unit
    override fun forgetPending() = Unit
    override suspend fun signOut() = Unit
    override suspend fun forgetDeleted() = Unit
    override fun farewell(): String? = null
    override suspend fun expired() = Unit
}
