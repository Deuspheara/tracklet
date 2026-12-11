package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.LocalMenuAnchor
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.MenuAnchor
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.names
import app.tavren.tracklet.feature.issues.parts.DisplayMenu
import app.tavren.tracklet.feature.issues.parts.FilterBar
import app.tavren.tracklet.feature.issues.parts.FilterMenu
import app.tavren.tracklet.feature.issues.parts.ViewCard
import app.tavren.tracklet.feature.issues.parts.ViewKeeping
import app.tavren.tracklet.model.IssueFilter
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.ListView
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.SavedView
import app.tavren.tracklet.model.StateKind
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test
import org.robolectric.RuntimeEnvironment

/** TRK-243: what narrows and lays out a list, on a wide window, opened where the button is. */
class ListPopoversScreenshotTest : ScreenshotSuite() {
    private val directory = names.copy(
        labels = listOf(Label("l", "infra", "#5f64d5"), Label("m", "mobile", "#eb5757")),
        projects = listOf(Project("p", "Project Atlas", "#4cb782"))
    )
    private val filter = IssueFilter(setOf(StateKind.Started, StateKind.Todo), setOf(Priority.Urgent))

    @Composable
    private fun Wide(look: Look, x: Dp, y: Dp, dark: Boolean, content: @Composable () -> Unit) {
        val point = with(LocalDensity.current) { Offset(x.toPx(), y.toPx()) }
        val anchor = MenuAnchor().apply { this.point = point }
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look, LocalMenuAnchor provides anchor) {
                Screen { Box(Modifier.fillMaxSize()) { content() } }
            }
        }
    }

    @Test
    fun filterTablet() = screenshot("popover-filter-m3-1000", width = 1000, height = 560) {
        Wide(Look.Material, 380.dp, 70.dp, dark = true) {
            FilterMenu(filter, directory, {}, ViewKeeping.Save, {}, {}, showing = 1)
        }
    }

    @Test
    fun filterLaptop() = screenshot("popover-filter-1366", width = 1366, height = 560) {
        Wide(Look.Desktop, 900.dp, 70.dp, dark = false) {
            FilterMenu(filter, directory, {}, ViewKeeping.Save, {}, {}, showing = 3)
        }
    }

    @Test
    fun displayLaptop() = screenshot("popover-display-1366", width = 1366, height = 560) {
        Wide(Look.Desktop, 1000.dp, 70.dp, dark = true) {
            DisplayMenu(ListView(), {}, ViewKeeping.Save, {}, {}, showing = 0)
        }
    }

    @Test
    fun displayFrench() {
        RuntimeEnvironment.setQualifiers("+fr")
        screenshot("popover-display-1366-fr", width = 1366, height = 560) {
            Wide(Look.Desktop, 1000.dp, 70.dp, dark = false) {
                DisplayMenu(ListView(), {}, ViewKeeping.Save, {}, {}, showing = 0)
            }
        }
    }

    @Test
    fun chips() = screenshot("filter-bar-1000", width = 1000, height = 160) {
        Wide(Look.Material, 0.dp, 0.dp, dark = false) {
            FilterBar(
                filter.copy(labelIds = setOf("l", "m"), projectIds = setOf("p")),
                directory,
                {},
                {}
            )
        }
    }

    @Test
    fun saveAsView() = screenshot("view-card-1000", width = 1000, height = 560) {
        Wide(Look.Material, 0.dp, 0.dp, dark = false) { ViewCard(null, "team", { _, _ -> }, {}, {}) }
    }

    @Test
    fun editView() = screenshot("view-card-edit-1366", width = 1366, height = 560) {
        Wide(Look.Desktop, 0.dp, 0.dp, dark = true) {
            ViewCard(SavedView("v", "Urgent work", "me", filter = "{}", shared = true), null, { _, _ -> }, {}, {})
        }
    }

    // TRK-258: Space on a row.
    @Test
    fun peek() = screenshot("peek-1000", width = 1000, height = 520) {
        val issue = app.tavren.tracklet.model.Issue(
            "1", "ENG-41", "Checkout fails with a saved card", "team", "todo", Priority.High,
            labelIds = listOf("l"), projectId = "p", dueOn = 20_800
        )
        Wide(Look.Material, 380.dp, 70.dp, dark = false) { PeekCard(issue, directory, {}, {}) }
    }
}
