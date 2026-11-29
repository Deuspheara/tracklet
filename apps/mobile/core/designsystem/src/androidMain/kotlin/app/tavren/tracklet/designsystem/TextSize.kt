package app.tavren.tracklet.designsystem

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

/** From this text size on, one line holds too little of a title to tell it by. */
private const val LARGE = 1.3f

/** The lines a title in a list may take: two, and three for someone who asked for large text. */
@Composable
fun listTitleLines(): Int = if (LocalDensity.current.fontScale >= LARGE) 3 else 2
