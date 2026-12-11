package app.tavren.tracklet.feature.auth

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.data.SessionState
import app.tavren.tracklet.designsystem.AppMark
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.presentation.message
import kotlinx.coroutines.delay
import org.koin.compose.viewmodel.koinViewModel

/**
 * Everything before someone is signed in: the kept session being taken up, why it could not be,
 * or sign-in. `onOpenMail` opens the phone's mail app, where the platform can.
 */
@Composable
fun EntryScreen(defaultServer: String, onOpenMail: (() -> Unit)? = null, model: EntryViewModel = koinViewModel()) {
    when (val state = model.state.collectAsStateWithLifecycle().value) {
        SessionState.Restoring -> Starting()

        is SessionState.Stalled -> Stalled(state.failure, model::retry, model::logOut)

        SessionState.SignedOut -> SignInScreen(defaultServer, onOpenMail)

        // The shell takes over on the next frame.
        is SessionState.SignedIn -> Starting()
    }
}

/** The launch screen carried on: the mark stays where the system drew it. */
@Composable
internal fun Starting() {
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(700)
        slow = true
    }
    Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas), contentAlignment = Alignment.Center) {
        AppMark(128.dp)
        if (slow) {
            Loading(modifier = Modifier.offset(y = 120.dp), size = 56.dp)
        }
    }
}

/** Over everything else once the server no longer answers a version this old. */
@Composable
fun UpdateRequiredScreen(model: EntryViewModel = koinViewModel()) {
    UpdateRequired(model::checkAgain)
}

@Composable
internal fun UpdateRequired(onRetry: () -> Unit) = Halt(
    stringResource(R.string.phone_outdated_title),
    stringResource(R.string.phone_outdated_detail)
) {
    PrimaryButton(stringResource(R.string.phone_stalled_retry), onRetry)
}

@Composable
internal fun Stalled(failure: Failure, onRetry: () -> Unit, onLogOut: () -> Unit) =
    Halt(stringResource(R.string.phone_stalled_title), failure.message()) {
        PrimaryButton(stringResource(R.string.phone_stalled_retry), onRetry)
        WordButton(stringResource(R.string.phone_stalled_logOut), onLogOut)
    }

/** The app cannot go on: what happened, and what can be done about it. */
@Composable
private fun Halt(title: String, words: String, actions: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize().background(Tracklet.colors.canvas), contentAlignment = Alignment.Center) {
        Column(
            Modifier.widthIn(max = 420.dp).padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.md),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            AppMark(72.dp, raised = true)
            Text(
                title,
                style = Tracklet.type.title,
                color = Tracklet.colors.text,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = Space.md).semantics { heading() }
            )
            Text(
                words,
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textTertiary,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(bottom = Space.md)
            )
            actions()
        }
    }
}
