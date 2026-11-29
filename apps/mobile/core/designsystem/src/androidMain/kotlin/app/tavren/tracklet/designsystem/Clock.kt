package app.tavren.tracklet.designsystem

import androidx.compose.runtime.staticCompositionLocalOf
import app.tavren.tracklet.presentation.WallClock

/** The time screens read. */
val LocalWallClock = staticCompositionLocalOf { WallClock() }
