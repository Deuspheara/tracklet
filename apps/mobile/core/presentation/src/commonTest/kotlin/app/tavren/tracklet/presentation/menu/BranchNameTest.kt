package app.tavren.tracklet.presentation.menu

import kotlin.test.Test
import kotlin.test.assertEquals

class BranchNameTest {
    @Test
    fun itIsTheDesktopsDefaultPattern() {
        assertEquals(
            "ada/eng-12-fix-login-bug",
            branchName("Ada Lovelace", "ENG-12", "Fix:  login -- bug!")
        )
    }

    @Test
    fun aLongTitleIsCutAndAMissingNameIsMe() {
        assertEquals("me/eng-1-${"a".repeat(48)}", branchName("", "ENG-1", "a".repeat(100)))
    }
}
