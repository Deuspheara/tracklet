package app.tavren.tracklet.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import app.tavren.tracklet.data.SessionRepository
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.feature.auth.EntryScreen
import app.tavren.tracklet.feature.auth.UpdateRequiredScreen
import app.tavren.tracklet.feature.compose.NewIssueScreen
import app.tavren.tracklet.feature.settings.SettingsScreen
import org.koin.compose.koinInject

/** Sign-in until someone is signed in, then the platform's shell around the tabs. */
@Composable
fun TrackletRoot(defaultServer: String, onOpenMail: () -> Unit, shell: @Composable () -> Unit) {
    val session: SessionRepository = koinInject()
    val state by session.state.collectAsStateWithLifecycle()
    val outdated by session.updateRequired.collectAsStateWithLifecycle()
    AppTheme {
        if (outdated) {
            UpdateRequiredScreen()
            return@AppTheme
        }
        val where = (state as? SessionState.SignedIn)?.visit
        // What screens remember belongs to one person's visit of one workspace, and goes with it.
        key(where) {
            val owner = rememberViewModelStoreOwner()
            CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
                if (where == null) EntryScreen(defaultServer, onOpenMail) else Surroundings(shell)
            }
        }
    }
}

/** The settings, in the platform's own container, as the new issue sheet is. */
@Composable
fun SettingsSheet(onClose: () -> Unit, underStatusBar: Boolean = true) {
    SettingsScreen(onClose, underStatusBar)
}

/**
 * The new issue sheet, in the platform's own container. `underStatusBar` is false when that
 * container already starts below the status bar.
 */
@Composable
fun NewIssueSheet(onClose: () -> Unit, underStatusBar: Boolean = true) {
    NewIssueScreen(onClose, underStatusBar)
}
