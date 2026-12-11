package app.tavren.tracklet.feature.auth

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.CircleButton
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.generated.TrackletIcons

/** The widest a form grows on a tablet. */
private val FormWidth = 420.dp

/**
 * A page of sign-in: a back button where there is a way back, the content scrolling above the
 * keyboard, and the footer held at the bottom. `centred` content stands in the middle of the
 * screen; a form starts at the top, where it stays still while the keyboard comes and goes.
 */
@Composable
internal fun Page(
    onBack: (() -> Unit)? = null,
    centred: Boolean = false,
    footer: @Composable ColumnScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit
) {
    Column(
        Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Row(
            Modifier.fillMaxWidth().height(64.dp).padding(horizontal = Space.lg),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (onBack != null) CircleButton(TrackletIcons.Back, stringResource(R.string.phone_back), onBack)
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
            Column(
                Modifier
                    .verticalScroll(rememberScrollState())
                    .widthIn(max = FormWidth)
                    .fillMaxWidth()
                    .heightIn(min = maxHeight)
                    .padding(horizontal = Space.screen, vertical = Space.sm),
                verticalArrangement = Arrangement.spacedBy(
                    Space.md,
                    if (centred) Alignment.CenterVertically else Alignment.Top
                ),
                horizontalAlignment = Alignment.CenterHorizontally,
                content = content
            )
        }
        Column(
            Modifier.widthIn(max = FormWidth).fillMaxWidth().padding(horizontal = Space.screen, vertical = Space.md),
            horizontalAlignment = Alignment.CenterHorizontally,
            content = footer
        )
    }
}

@Composable
internal fun Title(text: String, style: TextStyle = Tracklet.type.title) {
    Text(
        text,
        style = style,
        color = Tracklet.colors.text,
        textAlign = TextAlign.Center,
        modifier = Modifier.semantics { heading() }
    )
}
