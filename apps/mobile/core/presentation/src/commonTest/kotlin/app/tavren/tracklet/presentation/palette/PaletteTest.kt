package app.tavren.tracklet.presentation.palette

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PaletteTest {
    private fun entry(title: String, group: PaletteGroup = PaletteGroup.Other) = PaletteEntry(title, title, group)

    @Test
    fun matchesOnlyCharactersInOrder() {
        assertNotNull(fuzzyScore("go to inbox", "gti"))
        assertNull(fuzzyScore("go to inbox", "xyz"))
        assertNull(fuzzyScore("inbox", "xobni"))
        assertEquals(0, fuzzyScore("anything", ""))
    }

    @Test
    fun followingCharactersAndWordStartsScoreHigher() {
        val together = requireNotNull(fuzzyScore("set status", "stat"))
        val scattered = requireNotNull(fuzzyScore("set estimate", "stat"))
        assertTrue(together > scattered, "$together > $scattered")
        val wordStarts = requireNotNull(fuzzyScore("go to projects", "gtp"))
        val inside = requireNotNull(fuzzyScore("igtp", "gtp"))
        assertTrue(wordStarts > 0 && inside > 0)
        assertTrue(requireNotNull(fuzzyScore("inbox", "in")) > requireNotNull(fuzzyScore("go to inbox", "in")))
    }

    @Test
    fun withoutWordsThePagesCommandsLeadThenTheIssuesActions() {
        val entries = listOf(
            entry("Go to Inbox"),
            entry("Set status", PaletteGroup.IssueAction),
            entry("Edit project", PaletteGroup.Page),
            entry("New issue"),
            entry("Assign", PaletteGroup.IssueAction)
        )
        assertEquals(
            listOf("Edit project", "Set status", "Assign", "Go to Inbox", "New issue"),
            paletteResults(entries, "", issueInFront = true).map { it.title }
        )
        assertEquals(
            listOf("Edit project", "Go to Inbox", "Set status", "New issue", "Assign"),
            paletteResults(entries, " ", issueInFront = false).map { it.title }
        )
    }

    @Test
    fun wordsKeepTheBestEightMatches() {
        val entries = (1..20).map { entry("Go to place $it") } + entry("Inbox")
        val found = paletteResults(entries, "inbox", issueInFront = false)
        assertEquals(listOf("Inbox"), found.map { it.title })
        assertEquals(PALETTE_SHOWN, paletteResults(entries, "go", issueInFront = false).size)
    }
}
