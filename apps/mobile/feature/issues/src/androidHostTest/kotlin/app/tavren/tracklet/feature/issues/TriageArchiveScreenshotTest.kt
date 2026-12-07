package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.archive.ArchiveActions
import app.tavren.tracklet.feature.issues.archive.ArchiveContent
import app.tavren.tracklet.feature.issues.archive.ArchiveState
import app.tavren.tracklet.feature.issues.triage.TeamChoice
import app.tavren.tracklet.feature.issues.triage.TriageActions
import app.tavren.tracklet.feature.issues.triage.TriageContent
import app.tavren.tracklet.feature.issues.triage.TriageState
import app.tavren.tracklet.model.PutAway
import app.tavren.tracklet.model.PutAwayIssue
import app.tavren.tracklet.model.TeamArchive
import app.tavren.tracklet.model.TriageQueue
import app.tavren.tracklet.model.WaitingIssue
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-257: the triage and archive pages, wide windows. */
class TriageArchiveScreenshotTest : ScreenshotSuite() {
    private val teams = listOf(TeamChoice("t1", "Engineering"), TeamChoice("t2", "Design"))

    private val queue = TriageQueue(
        enabled = true,
        requirePriority = false,
        snoozed = 2,
        waiting = listOf(
            WaitingIssue("1", "ENG-41", "Checkout fails with a saved card", 1, "s", null),
            WaitingIssue("2", "ENG-42", "Receipt email is blank on Android", 0, "s", null),
            WaitingIssue("3", "ENG-43", "Dark mode flashes on launch", 3, "s", 1_000L)
        )
    )

    private val archive = TeamArchive(
        keptDays = 30,
        issues = listOf(PutAwayIssue("a", "ENG-12", "Name the release", 1_000)),
        deleted = listOf(PutAwayIssue("d", "ENG-30", "Duplicate of ENG-29", 2_000)),
        projects = listOf(PutAway("p", "Atlas launch", 3_000)),
        cycles = listOf(PutAway("c", "Cycle 4", 4_000))
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, content: @Composable () -> Unit) {
        TrackletTheme(dark = dark) { CompositionLocalProvider(LocalLook provides look) { content() } }
    }

    @Test
    fun triage() = screenshot("triage-1000", width = 1000, height = 520) {
        Window(Look.Material, false) {
            TriageContent(TriageState(teams, "t1", queue, loading = false), TriageActions())
        }
    }

    @Test
    fun triageDark() = screenshot("triage-dark-1000", width = 1000, height = 520) {
        Window(Look.Desktop, true) {
            TriageContent(TriageState(teams, "t1", queue, loading = false), TriageActions())
        }
    }

    @Test
    fun triageOff() = screenshot("triage-off-1000", width = 1000, height = 320) {
        Window(Look.Material, false) {
            TriageContent(
                TriageState(teams, "t1", queue.copy(enabled = false), loading = false),
                TriageActions()
            )
        }
    }

    @Test
    fun archive() = screenshot("archive-1000", width = 1000, height = 520) {
        Window(Look.Material, false) {
            ArchiveContent(ArchiveState(teams, "t1", archive, loading = false), ArchiveActions(), now = 100_000)
        }
    }

    @Test
    fun archiveEmpty() = screenshot("archive-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false) {
            ArchiveContent(
                ArchiveState(teams, "t1", TeamArchive(30, emptyList(), emptyList(), emptyList(), emptyList()), false),
                ArchiveActions(),
                now = 100_000
            )
        }
    }
}
