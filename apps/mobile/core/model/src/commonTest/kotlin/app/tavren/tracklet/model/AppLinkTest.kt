package app.tavren.tracklet.model

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class AppLinkTest {
    @Test
    fun theMailedLinkCarriesItsServerAndTheCode() {
        assertEquals(
            AppLink.SignIn("ml_a-B_9", "012345", "https://tracklet.tavren.app"),
            AppLink.parse("https://Tracklet.tavren.app/auth/app#ml_a-B_9&code=012345")
        )
        assertEquals(
            AppLink.SignIn("ml_a", "012345", "http://10.0.2.2:8098"),
            AppLink.parse("http://10.0.2.2:8098/tracklet/auth/app#ml_a&code=012345")
        )
    }

    @Test
    fun theAppsOwnSchemeNamesNoServer() {
        assertEquals(
            AppLink.SignIn("ml_a", "123456", null),
            AppLink.parse("tracklet://auth/ml_a?code=123456")
        )
        assertEquals(AppLink.SignIn("ml_a", null, null), AppLink.parse("tracklet://auth/ml_a"))
    }

    @Test
    fun issuesOpenFromBothForms() {
        assertEquals(AppLink.Issue("ENG-12"), AppLink.parse("https://tracklet.tavren.app/open#ENG-12"))
        assertEquals(AppLink.Issue("ENG-12"), AppLink.parse("tracklet://issue/ENG-12"))
    }

    @Test
    fun theBrowsersAddressOfAnIssueNamesItsWorkspace() {
        assertEquals(
            AppLink.Issue("ENG-12", "demo"),
            AppLink.parse("https://tracklet.tavren.app/app/demo/issue/ENG-12?tab=1")
        )
        assertEquals(
            AppLink.Issue("ENG-12", "side-project"),
            AppLink.parse("https://host.test/tracker/app/side-project/issue/ENG-12/")
        )
        assertNull(AppLink.parse("https://tracklet.tavren.app/app/demo/projects/p"))
        assertNull(AppLink.parse("https://tracklet.tavren.app/app/demo/issue/nothing"))
    }

    @Test
    fun projectsOpenFromTheirAddresses() {
        val id = "01a2142a-ae52-71dd-aaf1-d50e2523821d"

        assertEquals(
            AppLink.Project(id, "demo"),
            AppLink.parse("https://tracklet.tavren.app/app/demo/project/$id")
        )
        assertEquals(
            AppLink.Project(id, "demo"),
            AppLink.parse("https://tracklet.tavren.app/app/demo/project/$id/overview")
        )
        assertEquals(AppLink.Project(id), AppLink.parse("tracklet://project/$id"))
        assertNull(AppLink.parse("tracklet://project/atlas"))
        assertNull(AppLink.parse("https://tracklet.tavren.app/app/demo/team/$id"))
    }

    @Test
    fun anythingElseIsRefused() {
        listOf(
            "https://tracklet.tavren.app/",
            "https://tracklet.tavren.app/auth/open#ml_a",
            "https:///auth/app#ml_a",
            "https://tracklet.tavren.app/auth/app#inv_a&code=123456",
            "tracklet://auth/ml_a/../x",
            "tracklet://invite/inv_a",
            "tracklet://issue/not an issue",
            "mailto:ada@demo.test",
            ""
        ).forEach { assertNull(AppLink.parse(it), it) }
    }
}
