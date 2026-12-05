package app.tavren.tracklet.designsystem

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance

/** Whose look the controls round the pages take. */
enum class Look {
    /** The phone's, as it has always been. */
    Phone,

    /** A tablet's: Material 3 Expressive for the rail, the new issue button, buttons and chips. */
    Material,

    /** A laptop's (a Googlebook, a desktop window): the desktop app's. */
    Desktop
}

/** The look of the frame and controls; only a wide window's frame sets it. */
val LocalLook = staticCompositionLocalOf { Look.Phone }

/** Material 3's tonal colours for a tablet's frame, made from the theme's accent. */
@Immutable
data class MaterialTones(
    /** The secondary container: the lit place, the new issue button. */
    val secondary: Color,
    val onSecondary: Color,
    /** A surface above the page, as a menu's or a search view's. */
    val surfaceHigh: Color,
    val outline: Color
)

/** The tones of the validated prototype (TRK-228, style v2), on the current theme. */
@Composable
fun materialTones(): MaterialTones {
    val colors = Tracklet.colors
    return if (colors.window.luminance() < 0.5f) {
        MaterialTones(
            secondary = lerp(colors.canvas, colors.accent, 0.32f),
            onSecondary = Color(0xFFE1E0FF),
            surfaceHigh = Color(0xFF29292E),
            outline = Color(0xFF47464F)
        )
    } else {
        MaterialTones(
            secondary = lerp(Color.White, colors.accent, 0.20f),
            onSecondary = Color(0xFF14166B),
            surfaceHigh = Color(0xFFE9E8EE),
            outline = Color(0xFFC7C5D0)
        )
    }
}
