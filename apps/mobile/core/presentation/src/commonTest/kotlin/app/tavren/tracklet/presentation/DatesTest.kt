package app.tavren.tracklet.presentation

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.datetime.LocalDate

class DatesTest {
    private val friday = LocalDate(2026, 11, 27).toEpochDays()

    @Test
    fun timesAreSaidShortly() {
        val now = 10 * 86_400_000L
        assertEquals("just now", ago(now - 30_000, now))
        assertEquals("5min ago", ago(now - 300_000, now))
        assertEquals("3h ago", ago(now - 3 * 3_600_000, now))
        assertEquals("2d ago", ago(now - 2 * 86_400_000, now))
        // A clock that runs behind the server's shows nothing from the future.
        assertEquals("just now", ago(now + 60_000, now))
    }

    @Test
    fun aDayNamesItsYearOnlyWhenItIsAnother() {
        assertEquals("Dec 3", formatDay(LocalDate(2026, 12, 3).toEpochDays(), friday))
        assertEquals("Jan 4, 2027", formatDay(LocalDate(2027, 1, 4).toEpochDays(), friday))
    }

    @Test
    fun theOfferedDueDaysLieAhead() {
        val days = dueChoices(friday).toMap()
        assertEquals(friday + 7, days["End of this week"])
        assertEquals(friday + 3, days["Next week"])
        assertEquals(LocalDate(2026, 12, 27).toEpochDays(), days["In a month"])
    }
}
