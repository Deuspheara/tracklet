package app.tavren.tracklet.designsystem

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * What lies over a whole screen. The platform shell takes its bar out of the way of it, as the
 * bar is drawn above everything a screen draws.
 */
class Covers {
    private var count by mutableIntStateOf(0)
    private var cards by mutableIntStateOf(0)

    /** Something covers the screen. */
    val covered: Boolean get() = count > 0

    /** A card lies over the screen, which then answers to nothing, a screen reader included. */
    val modal: Boolean get() = cards > 0

    internal fun add(modal: Boolean) {
        count += 1
        if (modal) cards += 1
    }

    internal fun remove(modal: Boolean) {
        count -= 1
        if (modal) cards -= 1
    }
}

val LocalCovers = staticCompositionLocalOf { Covers() }

/**
 * Say, for as long as this is shown, that the screen is covered. `modal` for a card drawn beside
 * the [Screen] it lies over, which is then out of reach.
 */
@Composable
fun CoversScreen(modal: Boolean = false) {
    val covers = LocalCovers.current
    DisposableEffect(covers, modal) {
        covers.add(modal)
        onDispose { covers.remove(modal) }
    }
}
