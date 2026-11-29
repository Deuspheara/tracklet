package app.tavren.tracklet.shared

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.Appearance
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.ThemeChoice
import org.koin.compose.koinInject

/** Whether the app is drawn dark: as chosen, or as the system is. */
@Composable
fun appIsDark(): Boolean {
    val appearance: Appearance = koinInject()
    val chosen by appearance.theme.collectAsStateWithLifecycle()
    return when (chosen) {
        ThemeChoice.System -> isSystemInDarkTheme()
        ThemeChoice.Light -> false
        ThemeChoice.Dark -> true
    }
}

/** Our theme, as the person chose to see it. */
@Composable
internal fun AppTheme(content: @Composable () -> Unit) = TrackletTheme(dark = appIsDark(), content = content)
