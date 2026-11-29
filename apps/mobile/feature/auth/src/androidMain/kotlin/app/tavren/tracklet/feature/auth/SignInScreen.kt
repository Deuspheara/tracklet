package app.tavren.tracklet.feature.auth

import androidx.compose.animation.AnimatedContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.backShrinks
import app.tavren.tracklet.designsystem.pageBack
import app.tavren.tracklet.designsystem.pageForward
import org.koin.compose.viewmodel.koinViewModel

@Composable
fun SignInScreen(defaultServer: String, onOpenMail: (() -> Unit)? = null, model: SignInViewModel = koinViewModel()) {
    LaunchedEffect(defaultServer) { model.start(defaultServer) }
    val state by model.state.collectAsStateWithLifecycle()
    SignInContent(state, model::on, onOpenMail)
}

/** The pages of sign-in, in the order they are walked. */
private enum class Page { Welcome, Email, Code, Confirm }

@Composable
internal fun SignInContent(state: SignInState, on: (SignInEvent) -> Unit, onOpenMail: (() -> Unit)?) {
    val page = when {
        state.confirm != null -> Page.Confirm
        state.step == SignInStep.Welcome -> Page.Welcome
        state.step == SignInStep.Email -> Page.Email
        else -> Page.Code
    }
    val back = backShrinks(enabled = page != Page.Welcome) { on(SignInEvent.Back) }
    Screen {
        AnimatedContent(
            targetState = page,
            modifier = back,
            transitionSpec = { if (targetState > initialState) pageForward() else pageBack() }
        ) { shown ->
            when (shown) {
                Page.Welcome -> WelcomePage(state, on)

                Page.Email -> EmailPage(state, on)

                Page.Code -> CodePage(state, on, onOpenMail)

                Page.Confirm -> {
                    // Kept while the page leaves, after the question itself is gone.
                    val last = remember { mutableStateOf(state.confirm) }
                    state.confirm?.let { last.value = it }
                    last.value?.let { ConfirmPage(it, state, on) }
                }
            }
        }
    }
}
