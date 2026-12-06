package app.tavren.tracklet.designsystem

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** What a wide window draws in the middle or as a strip: a confirm, a dialog of choices, a modal. */
class DialogScreenshotTest : ScreenshotSuite() {
    @Composable
    private fun Over(look: Look, dark: Boolean, content: @Composable () -> Unit) {
        val point = with(LocalDensity.current) { Offset(300.dp.toPx(), 140.dp.toPx()) }
        val anchor = MenuAnchor().apply { this.point = point }
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look, LocalMenuAnchor provides anchor) {
                Screen {
                    Box(Modifier.fillMaxSize()) {
                        Text("A page, behind the card.", Modifier.padding(Space.screen))
                        content()
                    }
                }
            }
        }
    }

    @Test
    fun confirmOnATablet() = screenshot("confirm-m3-800", height = 480, width = 800) {
        Over(Look.Material, dark = false) {
            ConfirmCard("Delete this comment?", "This cannot be undone.", "Delete for good", {}, {}, keep = "Keep it")
        }
    }

    @Test
    fun confirmOnALaptop() = screenshot("confirm-1100", height = 480, width = 1100) {
        Over(Look.Desktop, dark = true) {
            ConfirmCard("Delete this comment?", "This cannot be undone.", "Delete for good", {}, {}, keep = "Keep it")
        }
    }

    @Test
    fun confirmOnAPhone() = screenshot("confirm-phone", height = 640, width = 360) {
        Over(Look.Phone, dark = false) {
            ConfirmCard("Delete this comment?", "This cannot be undone.", "Delete for good", {}, {}, keep = "Keep it")
        }
    }

    @Test
    fun choicesInADialog() = screenshot("choice-dialog-1100", height = 560, width = 1100) {
        Over(Look.Desktop, dark = true) {
            ChoiceDialog("Remind me", {}) {
                items(listOf("Later today", "Tomorrow", "Next week", "In a month")) {
                    PickerRow(it, false, {}, detail = "Mon 9:00")
                }
            }
        }
    }

    @Test
    fun reactions() = screenshot("reaction-strip-1100", height = 400, width = 1100) {
        Over(Look.Desktop, dark = false) {
            EmojiStrip(
                "Reaction",
                listOf("👍", "👎", "❤️", "🎉", "😄", "👀", "🚀", "✅").map { it to "Emoji" },
                {},
                {}
            )
        }
    }

    @Test
    fun modal() = screenshot("modal-1100", height = 640, width = 1100) {
        Over(Look.Material, dark = false) {
            ModalCard("New issue", {}, width = 720.dp, height = 480.dp, scrimCloses = false) {
                Text("Issue title", Modifier.padding(Space.xl), style = Tracklet.type.title)
            }
        }
    }
}
