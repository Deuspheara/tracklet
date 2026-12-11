package app.tavren.tracklet.feature.inbox

import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalWallClock
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.InboxView
import app.tavren.tracklet.model.NoticeKind
import app.tavren.tracklet.presentation.WallClock
import app.tavren.tracklet.testing.LargeText
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import kotlinx.datetime.TimeZone
import org.robolectric.RuntimeEnvironment

private const val HOUR = 3_600_000L

/** Thursday 14 May 2026, 09:00 UTC. */
private const val NOW = 1_778_749_200_000L

class InboxScreenshotTest : ScreenshotSuite() {
    private fun row(id: String, kind: NoticeKind, title: String, hours: Int, read: Boolean = false) =
        NoticeRow(notice(id, kind, at = NOW - hours * HOUR, read = read, title = title), grace)

    private val rows = listOf(
        row("1", NoticeKind.Reminder, "Create the creation flow", 1),
        row("4", NoticeKind.Comment, "Design the daily list, whose title is far too long for one line", 2),
        row("7", NoticeKind.Assigned, "Name the release", 20, read = true),
        row("2", NoticeKind.Mentioned, "Implement the completion toggle", 26, read = true)
    )

    private fun NoticeRow.snoozedFor(hours: Int) = copy(notice = notice.copy(snoozedUntil = NOW + hours * HOUR))

    private val listed = InboxState(rows = rows, unread = 2, loading = false)

    private fun capture(name: String, state: InboxState, dark: Boolean = false) = screenshot("inbox-$name") {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC })) {
                InboxContent(state, InboxActions())
            }
        }
    }

    @Test
    fun list() = capture("list", listed)

    @Test
    fun pushOffered() = capture("push", listed.copy(offersPush = true))

    @Test
    fun listDark() = capture("list-dark", listed, dark = true)

    @Test
    fun loading() = capture("loading", InboxState())

    @Test
    fun empty() = capture("empty", InboxState(loading = false))

    @Test
    fun nothingUnread() = capture("none-unread", InboxState(loading = false, view = InboxView(showRead = false)))

    @Test
    fun unreachable() = capture("unreachable", InboxState(loading = false, failure = Failure.Unreachable))

    @Test
    fun offline() = capture("offline", listed.copy(failure = Failure.Unreachable))

    @Test
    fun snoozed() = capture(
        "snoozed",
        listed.copy(
            rows = rows.mapIndexed { index, row -> if (index == 1) row.snoozedFor(24) else row },
            view = InboxView(showSnoozed = true)
        )
    )

    @Test
    fun filtered() = capture(
        "filtered",
        listed.copy(rows = rows.takeLast(1), view = InboxView(kinds = setOf(NoticeKind.Mentioned)), filteredOut = 3)
    )

    @Test
    fun actions() = capture("actions", listed.copy(acting = rows.first()))

    @Test
    fun filter() = capture(
        "filter",
        listed.copy(filtering = true, view = InboxView(kinds = setOf(NoticeKind.Mentioned)))
    )

    /** Text twice as large: nothing may be lost or pushed out of reach. */
    @Test
    fun largeText() = screenshot("inbox-large") {
        LargeText {
            TrackletTheme(dark = false) {
                CompositionLocalProvider(LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC })) {
                    InboxContent(listed, InboxActions())
                }
            }
        }
    }

    /** TRK-231: a tablet's inbox pane, its rows dense and rounded. */
    private fun tablet(name: String, dark: Boolean, look: Look = Look.Material) =
        screenshot(name, width = 600, height = 560) {
            TrackletTheme(dark = dark) {
                CompositionLocalProvider(
                    LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC }),
                    LocalLook provides look
                ) { InboxContent(listed, InboxActions()) }
            }
        }

    @Test
    fun tabletList() = tablet("inbox-m3-list", dark = false)

    @Test
    fun tabletListDark() = tablet("inbox-m3-list-dark", dark = true)

    /** TRK-223: a laptop's inbox pane. */
    @Test
    fun laptopList() = tablet("inbox-desktop-list-dark", dark = true, look = Look.Desktop)

    /** TRK-264: the notification whose issue is open beside the list. */
    @Test
    fun laptopOpenRow() = screenshot("inbox-desktop-open-dark", width = 400, height = 400) {
        TrackletTheme(dark = true) {
            CompositionLocalProvider(
                LocalWallClock provides WallClock({ NOW }, { TimeZone.UTC }),
                LocalLook provides Look.Desktop
            ) { InboxContent(listed.copy(open = listed.rows.first().notice.id), InboxActions()) }
        }
    }

    @Test
    fun listInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("list-fr", listed.copy(offersPush = true))
    }

    @Test
    fun actionsInFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        capture("actions-fr", listed.copy(acting = rows.first()))
    }
}
