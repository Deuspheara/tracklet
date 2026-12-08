package app.tavren.tracklet.designsystem

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.generated.DarkColors
import app.tavren.tracklet.designsystem.generated.LightColors
import app.tavren.tracklet.designsystem.generated.TrackletColors

/** Text sizes of a phone, in `sp` so that they follow the system's text size. */
data class TrackletType(
    val largeTitle: TextStyle = TextStyle(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold),
    val title: TextStyle = TextStyle(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.SemiBold),
    val body: TextStyle = TextStyle(fontSize = 17.sp, lineHeight = 24.sp),
    val bodyStrong: TextStyle = TextStyle(fontSize = 17.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold),
    val secondary: TextStyle = TextStyle(fontSize = 15.sp, lineHeight = 20.sp),
    val caption: TextStyle = TextStyle(fontSize = 13.sp, lineHeight = 18.sp)
)

/** A laptop's text: the desktop app's sizes, read from closer than a phone. */
private val DesktopType = TrackletType(
    largeTitle = TextStyle(fontSize = 20.sp, lineHeight = 28.sp, fontWeight = FontWeight.Bold),
    title = TextStyle(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold),
    body = TextStyle(fontSize = 13.sp, lineHeight = 20.sp),
    bodyStrong = TextStyle(fontSize = 13.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold),
    secondary = TextStyle(fontSize = 13.sp, lineHeight = 18.sp),
    caption = TextStyle(fontSize = 12.sp, lineHeight = 16.sp)
)

/** Distances shared by every screen. */
object Space {
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 20.dp
    val xxl = 32.dp

    /** The side margin of a screen. */
    val screen = 20.dp

    /** The smallest thing a finger can hit: 48dp on Android, which also covers iOS' 44pt. */
    val touch = 48.dp
}

private val LocalColors = staticCompositionLocalOf { LightColors }
private val LocalType = staticCompositionLocalOf { TrackletType() }

/** The current tokens. */
object Tracklet {
    val colors: TrackletColors
        @Composable @ReadOnlyComposable
        get() = LocalColors.current
    val type: TrackletType
        @Composable @ReadOnlyComposable
        get() = if (LocalLook.current == Look.Desktop) DesktopType else LocalType.current
}

/** Whether these are the colours of the dark look. */
private val TrackletColors.dark: Boolean get() = canvas.luminance() < DARK_BELOW

private const val DARK_BELOW = 0.5f

/** What a menu is drawn on: far enough from the page to be told apart from it, in either look. */
val TrackletColors.menu: Color get() = if (dark) popoverHover else popover

/** How much of the accent a chosen entry of a menu is filled with. */
private const val CHOSEN = 0.28f

/**
 * Our colours and type in Material's expressive look, with its springs: surfaces are solid and the
 * wallpaper's colours are not used.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TrackletTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val colors = if (dark) DarkColors else LightColors
    val type = TrackletType()
    MaterialExpressiveTheme(
        colorScheme = colors.toMaterial(dark),
        motionScheme = MotionScheme.expressive(),
        typography = Typography(bodyLarge = type.body, bodyMedium = type.secondary, bodySmall = type.caption)
    ) {
        CompositionLocalProvider(
            LocalColors provides colors,
            LocalType provides type,
            LocalIndication provides pressIndication(colors),
            content = content
        )
    }
}

/** Every role is one of ours, so that no component falls back on Material's own purple. */
private fun TrackletColors.toMaterial(dark: Boolean): ColorScheme {
    val tinted = accent.copy(alpha = CHOSEN).compositeOver(menu)
    return (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = accent,
        onPrimary = accentFg,
        primaryContainer = tinted,
        onPrimaryContainer = text,
        inversePrimary = textLink,
        secondary = textSecondary,
        onSecondary = canvas,
        secondaryContainer = controlActive,
        onSecondaryContainer = text,
        tertiary = accent,
        onTertiary = accentFg,
        tertiaryContainer = tinted,
        onTertiaryContainer = text,
        background = canvas,
        onBackground = text,
        surface = canvas,
        onSurface = text,
        surfaceVariant = controlActive,
        onSurfaceVariant = textTertiary,
        surfaceDim = window,
        surfaceBright = popover,
        surfaceContainerLowest = input,
        surfaceContainerLow = menu,
        surfaceContainer = popover,
        surfaceContainerHigh = menu,
        surfaceContainerHighest = controlActive,
        inverseSurface = text,
        inverseOnSurface = canvas,
        outline = borderStrong,
        outlineVariant = borderSubtle,
        error = danger,
        onError = accentFg,
        errorContainer = danger.copy(alpha = CHOSEN).compositeOver(menu),
        onErrorContainer = text,
        // No tint of the accent on raised surfaces.
        surfaceTint = canvas
    )
}
