package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Person
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class RolesTest {
    private fun person(id: String, isMember: Boolean = true) =
        Person(id, id, "#000000", isAgent = false, isMember = isMember)

    private fun directory(role: Int?) = Directory(
        workspaceId = "w",
        workspaceName = "W",
        myId = "me",
        teams = emptyList(),
        people = listOf(person("me"), person("other"), person("gone", isMember = false)),
        myRole = role
    )

    @Test
    fun aMemberDeletesOnlyWhatTheyCreated() {
        assertTrue(directory(1).mayDelete("me"))
        assertFalse(directory(1).mayDelete("other"))
        assertFalse(directory(1).mayDelete(""))
    }

    @Test
    fun anAdminOrAServerThatSaysNothingLeavesDeleteThere() {
        assertTrue(directory(2).mayDelete("other"))
        assertTrue(directory(3).mayDelete("other"))
        assertTrue(directory(null).mayDelete("other"))
    }

    @Test
    fun pickersLeaveOutWhoLeftUnlessAlreadyChosen() {
        assertEquals(listOf("me", "other"), directory(1).members().map { it.id })
        assertEquals(listOf("me", "other", "gone"), directory(1).members(listOf("gone")).map { it.id })
    }

    @Test
    fun theServersRefusalsAreSaidInTheAppsWords() {
        val notYours = Failure.Refused(
            "permission denied: only the person who created this, or an admin, can delete it"
        )
        val otherTeam = Failure.Refused(
            "permission denied: this is used by a team you are not in; ask someone in that team"
        )

        assertEquals(SharedWords.refusedNotYours, notYours.message())
        assertEquals(SharedWords.refusedOtherTeam, otherTeam.message())
        assertEquals("Not deleted. ${SharedWords.refusedNotYours}", notYours.said("Not deleted"))
        assertEquals("Not deleted", Failure.Unreachable.said("Not deleted"))
    }
}
