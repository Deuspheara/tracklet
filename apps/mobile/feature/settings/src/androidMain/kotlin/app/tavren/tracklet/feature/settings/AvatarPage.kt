/** The page where a person chooses the character, the face and the colour they are drawn with. */
package app.tavren.tracklet.feature.settings

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.CompanionAvatar
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.bottomClearance
import app.tavren.tracklet.designsystem.colorOf
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Companions
import app.tavren.tracklet.presentation.lookName

@Composable
internal fun AvatarPage(state: SettingsState, actions: SettingsActions) {
    val me = state.me
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottomClearance())) {
        if (me == null) return@LazyColumn
        item(key = "preview") {
            Box(Modifier.fillMaxWidth().padding(vertical = Space.xl), contentAlignment = Alignment.Center) {
                CompanionAvatar(me.look, me.color, me.isAgent, me.name, size = 96.dp)
            }
        }
        item(key = "characters") {
            Choices(stringResource(R.string.phone_settings_character)) {
                Companions.characters.forEach { character ->
                    val look = AvatarLook(character, me.look.face)
                    Tile(lookName(character), me.look.character == character, onClick = {
                        actions.avatar(look, null)
                    }) {
                        CompanionAvatar(look, me.color, me.isAgent, "", size = 40.dp)
                    }
                }
            }
        }
        item(key = "faces") {
            Choices(stringResource(R.string.phone_settings_face)) {
                Companions.faces.forEach { face ->
                    val look = AvatarLook(me.look.character, face)
                    Tile(lookName(face), me.look.face == face, onClick = { actions.avatar(look, null) }) {
                        CompanionAvatar(look, me.color, me.isAgent, "", size = 40.dp)
                    }
                }
            }
        }
        item(key = "colours") {
            Choices(stringResource(R.string.phone_settings_colour)) {
                Companions.swatches.forEach { swatch ->
                    val chosen = swatch.equals(me.color, ignoreCase = true)
                    Tile(lookName(swatch), chosen, round = true, onClick = { actions.avatar(me.look, swatch) }) {
                        Box(Modifier.size(30.dp).clip(CircleShape).background(colorOf(swatch)))
                    }
                }
            }
        }
        item(key = "default") {
            Box(Modifier.fillMaxWidth().padding(Space.screen), contentAlignment = Alignment.Center) {
                WordButton(stringResource(R.string.phone_settings_defaultAvatar), { actions.avatar(null, null) })
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Choices(title: String, tiles: @Composable () -> Unit) {
    Text(
        title,
        style = Tracklet.type.caption,
        color = Tracklet.colors.textTertiary,
        modifier = Modifier.padding(horizontal = Space.screen, vertical = Space.sm)
    )
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = Space.screen),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalArrangement = Arrangement.spacedBy(Space.sm)
    ) { tiles() }
}

/** One choice, ringed when it is the one made. `name` is what a screen reader says. */
@Composable
private fun Tile(
    name: String,
    chosen: Boolean,
    round: Boolean = false,
    onClick: () -> Unit,
    content: @Composable () -> Unit
) {
    val ring = if (chosen) Tracklet.colors.borderFocus else Tracklet.colors.borderSubtle
    Row(
        Modifier
            .size(48.dp)
            .clip(if (round) CircleShape else RoundedCornerShape(16.dp))
            .border(
                BorderStroke(if (chosen) 2.dp else 1.dp, ring),
                if (round) CircleShape else RoundedCornerShape(16.dp)
            )
            .clickable(onClick = onClick)
            .semantics {
                contentDescription = name
                role = Role.RadioButton
                selected = chosen
            },
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically
    ) { content() }
}
