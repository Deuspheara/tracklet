package app.tavren.tracklet.feature.auth

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.tavren.tracklet.designsystem.AppMark
import app.tavren.tracklet.designsystem.Autofill
import app.tavren.tracklet.designsystem.CodeField
import app.tavren.tracklet.designsystem.FormField
import app.tavren.tracklet.designsystem.Loading
import app.tavren.tracklet.designsystem.PrimaryButton
import app.tavren.tracklet.designsystem.SecondaryButton
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.presentation.message
import kotlin.math.hypot

/** The welcome page: the icon on a faint grid of dots, and one way on. */
@Composable
internal fun WelcomePage(state: SignInState, on: (SignInEvent) -> Unit) {
    Box(Modifier.fillMaxSize()) {
        DotGrid()
        Page(
            centred = true,
            footer = {
                SecondaryButton(stringResource(R.string.phone_welcome_start), {
                    on(SignInEvent.Continue)
                }, busy = state.busy)
            }
        ) {
            AppMark(128.dp, raised = true)
            Spacer(Modifier.height(Space.xxl))
            Text(
                stringResource(R.string.phone_welcome_greeting),
                style = Tracklet.type.body,
                color = Tracklet.colors.textTertiary
            )
            Title("Tracklet", Tracklet.type.largeTitle.copy(fontSize = 34.sp, lineHeight = 40.sp))
            state.notice?.let { Notice(it) }
            // A link that opened the app and could not be used says so here.
            Problem(state)
        }
    }
}

@Composable
internal fun EmailPage(state: SignInState, on: (SignInEvent) -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Page(
        onBack = { on(SignInEvent.Back) },
        footer = { ServerChoice(state, on) }
    ) {
        AppMark(64.dp, raised = true)
        Spacer(Modifier.height(Space.md))
        Title(stringResource(R.string.auth_email_title))
        Detail(stringResource(R.string.phone_email_detail))
        Spacer(Modifier.height(Space.sm))
        FormField(
            state.email,
            { on(SignInEvent.EmailChanged(it)) },
            stringResource(R.string.auth_email_label),
            keyboard = KeyboardOptions(
                capitalization = KeyboardCapitalization.None,
                autoCorrectEnabled = false,
                keyboardType = KeyboardType.Email,
                imeAction = ImeAction.Go
            ),
            actions = KeyboardActions { on(SignInEvent.Continue) },
            autofill = Autofill.Email,
            modifier = Modifier.focusRequester(focus)
        )
        Problem(state)
        PrimaryButton(
            stringResource(R.string.auth_email_submit),
            { on(SignInEvent.Continue) },
            enabled = state.canContinue,
            busy = state.busy
        )
        if (state.devSignIn) {
            WordButton(
                stringResource(R.string.phone_email_noCode),
                { on(SignInEvent.SignInWithoutCode) },
                enabled = state.canContinue && !state.busy
            )
        }
        Terms(state.termsAddress)
    }
}

/** What signing in accepts, which opens where it can be read. */
@Composable
private fun Terms(address: String) {
    val browser = LocalUriHandler.current
    Text(
        stringResource(R.string.phone_terms_accept),
        style = Tracklet.type.caption,
        color = Tracklet.colors.textSecondary,
        textAlign = TextAlign.Center,
        textDecoration = TextDecoration.Underline,
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button) { browser.openUri(address) }
            .padding(vertical = Space.md)
    )
}

@Composable
internal fun CodePage(state: SignInState, on: (SignInEvent) -> Unit, onOpenMail: (() -> Unit)?) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Page(
        onBack = { on(SignInEvent.Back) },
        footer = {
            if (onOpenMail != null) SecondaryButton(stringResource(R.string.phone_code_openMail), onOpenMail)
        }
    ) {
        AppMark(64.dp, raised = true)
        Spacer(Modifier.height(Space.md))
        Title(stringResource(R.string.auth_code_title))
        val sentTo = stringResource(R.string.phone_code_sentTo)
        Text(
            buildAnnotatedString {
                append("$sentTo\n")
                withStyle(SpanStyle(color = Tracklet.colors.text, fontWeight = FontWeight.SemiBold)) {
                    append(state.email)
                }
            },
            style = Tracklet.type.secondary,
            color = Tracklet.colors.textTertiary,
            textAlign = TextAlign.Center
        )
        Spacer(Modifier.height(Space.sm))
        if (state.digitCodes) {
            CodeField(
                state.code,
                { on(SignInEvent.CodeChanged(it)) },
                focus,
                refused = state.failure != null && state.code.isEmpty(),
                length = CODE_DIGITS,
                name = stringResource(R.string.phone_code_fieldName)
            )
        } else {
            FormField(
                state.code,
                { on(SignInEvent.CodeChanged(it)) },
                stringResource(R.string.phone_code_label),
                keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Go),
                actions = KeyboardActions { on(SignInEvent.Continue) },
                autofill = Autofill.EmailCode,
                modifier = Modifier.focusRequester(focus)
            )
        }
        Problem(state)
        if (!state.digitCodes) {
            PrimaryButton(
                stringResource(R.string.phone_code_submit),
                { on(SignInEvent.Continue) },
                enabled = state.canContinue,
                busy = state.busy
            )
        }
        Row(
            Modifier.heightIn(min = Space.touch),
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            when {
                state.busy && state.digitCodes -> {
                    Loading(stringResource(R.string.phone_code_signingIn), size = 24.dp)
                    Detail(stringResource(R.string.phone_code_signingInNow))
                }

                state.resendIn > 0 -> Detail(
                    stringResource(R.string.phone_code_resendIn, state.resendIn.toString().padStart(2, '0'))
                )

                else -> WordButton(
                    stringResource(R.string.phone_code_resend),
                    { on(SignInEvent.Resend) },
                    enabled = !state.busy
                )
            }
        }
    }
}

@Composable
internal fun ConfirmPage(asked: LinkConfirmation, state: SignInState, on: (SignInEvent) -> Unit) {
    Page(
        centred = true,
        footer = {
            Terms(asked.termsAddress)
            PrimaryButton(stringResource(R.string.auth_signIn), { on(SignInEvent.ConfirmLink) }, busy = state.busy)
            WordButton(stringResource(R.string.phone_confirm_cancel), { on(SignInEvent.Back) }, enabled = !state.busy)
        }
    ) {
        AppMark(96.dp, raised = true)
        Spacer(Modifier.height(Space.lg))
        Title(stringResource(R.string.phone_confirm_title))
        Text(asked.email, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text, textAlign = TextAlign.Center)
        Detail(stringResource(R.string.phone_confirm_warning))
        Problem(state)
    }
}

/** The server is named quietly: most people never change it. */
@Composable
private fun ServerChoice(state: SignInState, on: (SignInEvent) -> Unit) {
    if (state.changingServer) {
        FormField(
            state.server,
            { on(SignInEvent.ServerChanged(it)) },
            stringResource(R.string.phone_server_label),
            keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri)
        )
    } else {
        WordButton(
            stringResource(R.string.phone_server_chosen, state.server.substringAfter("://")),
            { on(SignInEvent.ChangeServer) },
            quiet = true
        )
    }
}

/** What happened before sign-in, such as the account being deleted. */
@Composable
private fun Notice(words: String) {
    Text(
        words,
        style = Tracklet.type.secondary,
        color = Tracklet.colors.textSecondary,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth().padding(top = Space.lg).semantics { liveRegion = LiveRegionMode.Polite }
    )
}

@Composable
private fun Problem(state: SignInState) {
    val failure = state.failure ?: return
    Text(
        failure.message(),
        style = Tracklet.type.secondary,
        color = Tracklet.colors.danger,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }
    )
}

@Composable
private fun Detail(text: String) {
    Text(text, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary, textAlign = TextAlign.Center)
}

/** Dots on a square grid, strongest around the icon and gone towards the edges. */
@Composable
private fun DotGrid() {
    val dot = Tracklet.colors.textQuaternary
    Canvas(Modifier.fillMaxSize()) {
        val step = 20.dp.toPx()
        val middle = Offset(size.width / 2, size.height * 0.4f)
        // Gone before the top edge, where the canvas starts under the status bar.
        val reach = middle.y
        var y = middle.y % step
        while (y < size.height) {
            var x = middle.x % step
            while (x < size.width) {
                val strength = 1f - hypot(x - middle.x, y - middle.y) / reach
                if (strength > 0f) drawCircle(dot, 1.2.dp.toPx(), Offset(x, y), alpha = strength * 0.6f)
                x += step
            }
            y += step
        }
    }
}
