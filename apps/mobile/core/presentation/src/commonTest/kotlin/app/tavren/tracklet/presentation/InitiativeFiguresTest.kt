package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Initiative
import app.tavren.tracklet.model.InitiativeStatus
import app.tavren.tracklet.model.ProjectInfo
import app.tavren.tracklet.model.ProjectStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class InitiativeFiguresTest {
    private fun initiative(id: String, status: InitiativeStatus, parent: String? = null, vararg projects: String) =
        Initiative(id, "Name $id", "", "", status, null, null, parent, projects.toList(), emptyList())

    private fun project(id: String, issues: Int, done: Int) =
        ProjectInfo(id, id, "", ProjectStatus.entries.first(), issues = issues, done = done)

    @Test
    fun theStatusesComeInTheOrderOfWhatIsGoingOn() {
        val sections = initiativeSections(
            listOf(
                initiative("a", InitiativeStatus.Completed),
                initiative("b", InitiativeStatus.Planned),
                initiative("c", InitiativeStatus.Active),
                initiative("d", InitiativeStatus.Active)
            )
        )
        assertEquals(
            listOf(InitiativeStatus.Active, InitiativeStatus.Planned, InitiativeStatus.Completed),
            sections.map { it.status }
        )
        assertEquals(listOf("c", "d"), sections.first().initiatives.map { it.id })
    }

    @Test
    fun subInitiativesAreThoseUnderIt() {
        val all = listOf(
            initiative("a", InitiativeStatus.Active),
            initiative("b", InitiativeStatus.Active, parent = "a"),
            initiative("c", InitiativeStatus.Active, parent = "b")
        )
        assertEquals(listOf("b"), subInitiatives(all, "a").map { it.id })
    }

    @Test
    fun progressIsTheFinishedIssuesOfItsProjects() {
        val projects = mapOf("p1" to project("p1", 10, 5), "p2" to project("p2", 10, 8))
        assertEquals(65, initiativeProgress(initiative("a", InitiativeStatus.Active, null, "p1", "p2"), projects))
        assertNull(initiativeProgress(initiative("a", InitiativeStatus.Active), projects))
        assertNull(initiativeProgress(initiative("a", InitiativeStatus.Active, null, "p3"), projects))
    }
}
