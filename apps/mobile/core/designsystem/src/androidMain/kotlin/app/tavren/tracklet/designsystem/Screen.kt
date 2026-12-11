package app.tavren.tracklet.designsystem

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.presentation.SharedWords

/** The height of a bar the platform shell floats over screens; zero where the system insets it. */
val LocalFloatingBarHeight = compositionLocalOf { 0.dp }

/**
 * A window wide enough for an issue's properties to stand in a rail beside its page, as on the
 * desktop, rather than above its description. False on phones and tablets.
 */
val LocalPropertiesRail = compositionLocalOf { false }

/** What a scrolling screen leaves free under its last row, so that no bar hides it. */
@Composable
fun bottomClearance(): Dp = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() +
    LocalFloatingBarHeight.current + Space.sm

/**
 * The solid ground of a screen, clear of the status bar and side cutouts. A screen inside a sheet
 * that already starts below the status bar passes `underStatusBar = false`.
 */
@Composable
fun Screen(modifier: Modifier = Modifier, underStatusBar: Boolean = true, content: @Composable () -> Unit) {
    val sides = if (underStatusBar) {
        WindowInsetsSides.Top + WindowInsetsSides.Horizontal
    } else {
        WindowInsetsSides.Horizontal
    }
    // What a card lies over cannot be touched, and is not to be read either.
    val hidden = if (LocalCovers.current.modal) Modifier.clearAndSetSemantics {} else Modifier
    Column(
        modifier
            .then(hidden)
            .fillMaxSize()
            .background(Tracklet.colors.canvas)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(sides))
    ) {
        content()
    }
}

/** The head of a top screen: its title on the left, its actions on the right. */
@Composable
fun ScreenHeader(title: String, glyph: ImageVector? = null, actions: @Composable () -> Unit = {}) {
    if (LocalLook.current == Look.Desktop) return DesktopHeader(title, null, glyph, actions = actions)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 64.dp)
            .padding(start = Space.screen, end = Space.lg),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            title,
            style = Tracklet.type.title,
            color = Tracklet.colors.text,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() }
        )
        actions()
    }
}

/** A screen with nothing to list says so quietly in its middle. */
@Composable
fun Notice(
    title: String,
    detail: String? = null,
    modifier: Modifier = Modifier.fillMaxSize(),
    glyph: ImageVector? = null,
    /** The words say what is awaited: the indicator is shown in their place. */
    loading: Boolean = false,
    action: @Composable () -> Unit = {}
) {
    Column(
        modifier.padding(Space.xxl),
        verticalArrangement = Arrangement.spacedBy(Space.sm, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        if (glyph != null) {
            Icon(
                glyph,
                contentDescription = null,
                tint = Tracklet.colors.textQuaternary,
                modifier = Modifier.size(64.dp)
            )
        }
        if (loading) {
            ScreenLoading(title)
        } else {
            Text(
                title,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary,
                textAlign = TextAlign.Center
            )
        }
        if (detail != null) {
            Text(
                detail,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textQuaternary,
                textAlign = TextAlign.Center
            )
        }
        action()
    }
}

/** A laptop's: one bar with the way back, the page's glyph and name, and its actions. */
@Composable
fun DesktopHeader(
    title: String,
    onBack: (() -> Unit)?,
    glyph: ImageVector?,
    tint: Color = Tracklet.colors.textSecondary,
    mark: (@Composable (Dp) -> Unit)? = null,
    actions: @Composable () -> Unit
) {
    DesktopBar {
        if (onBack != null) DesktopButton(onBack, glyph = TrackletIcons.Back, name = SharedWords.navBack)
        if (mark != null) {
            mark(16.dp)
        } else if (glyph != null) {
            Icon(glyph, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
        }
        Text(
            title,
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() }
        )
        actions()
    }
}
