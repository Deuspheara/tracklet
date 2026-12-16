/** The kinds of line the settings are made of. */
package app.tavren.tracklet.feature.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.Avatar
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.BlockedPerson
import app.tavren.tracklet.model.Device
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.presentation.ago

/** What a row's end says pressing it does. */
internal enum class Trail { Choice, Deeper, Away }

/** The coloured square that leads a row, so a page is scanned by its symbols. */
internal class Tile(val glyph: ImageVector, val color: TileColor)

internal enum class TileColor { Red, Green, Indigo, Blue, Orange, Gray }

@Composable
private fun TileColor.paint(): Color = when (this) {
    TileColor.Red -> Tracklet.colors.danger
    TileColor.Green -> Tracklet.colors.ok
    TileColor.Indigo -> Tracklet.colors.accent
    TileColor.Blue -> Tracklet.colors.info
    TileColor.Orange -> Tracklet.colors.urgent
    TileColor.Gray -> Tracklet.colors.statusBacklog
}

@Composable
private fun TileGlyph(tile: Tile) {
    Box(
        Modifier.size(28.dp).background(tile.color.paint(), RoundedCornerShape(7.dp)),
        contentAlignment = Alignment.Center
    ) {
        Icon(tile.glyph, contentDescription = null, tint = Tracklet.colors.accentFg, modifier = Modifier.size(16.dp))
    }
}

/** What the rows under it are about. */
@Composable
internal fun SectionTitle(words: String) {
    Text(
        words,
        style = Tracklet.type.caption,
        color = Tracklet.colors.textTertiary,
        modifier = Modifier
            .padding(start = Space.screen, end = Space.screen, top = Space.lg, bottom = Space.xs)
            .semantics { heading() }
    )
}

private fun line(onClick: (() -> Unit)?) = Modifier
    .fillMaxWidth()
    .then(if (onClick == null) Modifier else Modifier.clickable(role = Role.Button, onClick = onClick))
    .heightIn(min = 52.dp)
    .padding(horizontal = Space.screen, vertical = Space.sm)

@Composable
internal fun ValueRow(label: String, value: String, trail: Trail?, tile: Tile? = null, onClick: (() -> Unit)?) {
    Row(
        line(onClick),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        tile?.let { TileGlyph(it) }
        // The name is measured first, so a long value or a large text size never breaks it
        // inside a word.
        Text(label, style = Tracklet.type.body, color = Tracklet.colors.text)
        Text(
            value,
            style = Tracklet.type.body,
            color = Tracklet.colors.textTertiary,
            textAlign = TextAlign.End,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        trail?.let { TrailGlyph(it) }
    }
}

/** A name with what it is under it, leading further. */
@Composable
internal fun TwoLineRow(title: String, detail: String, onClick: () -> Unit) {
    Row(
        line(onClick),
        horizontalArrangement = Arrangement.spacedBy(Space.sm),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = Tracklet.type.body, color = Tracklet.colors.text)
            Text(detail, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        TrailGlyph(Trail.Deeper)
    }
}

@Composable
private fun TrailGlyph(trail: Trail) {
    val (image, turn) = when (trail) {
        Trail.Choice -> TrackletIcons.Switcher to 0f

        Trail.Deeper -> TrackletIcons.ChevronDown to -90f

        // The arrow that sends, turned to point away.
        Trail.Away -> TrackletIcons.Send to 45f
    }
    Icon(
        image,
        contentDescription = null,
        tint = Tracklet.colors.textTertiary,
        modifier = Modifier.size(16.dp).rotate(turn)
    )
}

@Composable
internal fun DangerRow(label: String, glyph: ImageVector, onClick: () -> Unit) {
    Row(line(onClick), verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = Tracklet.type.body, color = Tracklet.colors.danger, modifier = Modifier.weight(1f))
        Icon(glyph, contentDescription = null, tint = Tracklet.colors.danger, modifier = Modifier.size(18.dp))
    }
}

@Composable
internal fun Account(name: String, email: String, me: Person?, onClick: () -> Unit) {
    Row(
        line(onClick.takeIf { me != null }),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        me?.let { Avatar(it, size = 44.dp) }
        Column(Modifier.weight(1f)) {
            Text(name.ifEmpty { email }, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
            Text(email, style = Tracklet.type.secondary, color = Tracklet.colors.textTertiary)
        }
        if (me != null) TrailGlyph(Trail.Deeper)
    }
}

@Composable
internal fun SwitchRow(
    title: String,
    detail: String,
    checked: Boolean,
    enabled: Boolean = true,
    onChange: (Boolean) -> Unit
) {
    Row(
        Modifier
            .fillMaxWidth()
            // The whole line turns it.
            .toggleable(value = checked, enabled = enabled, role = Role.Switch, onValueChange = onChange)
            .padding(horizontal = Space.screen, vertical = Space.sm),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                title,
                style = Tracklet.type.body,
                color = if (enabled) Tracklet.colors.text else Tracklet.colors.textTertiary
            )
            if (detail.isNotEmpty()) {
                Text(detail, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            }
        }
        Switch(checked = checked, onCheckedChange = null, enabled = enabled)
    }
}

@Composable
internal fun DeviceRow(device: Device, now: Long, onSignOut: () -> Unit) {
    Row(
        line(null),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                device.name.ifEmpty {
                    stringResource(R.string.phone_settings_browserDevice)
                },
                style = Tracklet.type.body,
                color = Tracklet.colors.text
            )
            val used = device.usedAt ?: device.createdAt
            Text(
                if (device.current) {
                    stringResource(R.string.phone_settings_thisPhone)
                } else {
                    stringResource(R.string.phone_settings_lastUsed, ago(used, now))
                },
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
        }
        // Signing this phone out is "Log out".
        if (!device.current) WordButton(stringResource(R.string.phone_settings_signOut), onSignOut)
    }
}

@Composable
internal fun BlockedRow(person: BlockedPerson, unblock: String, onUnblock: () -> Unit) {
    Row(
        line(null),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(person.name, style = Tracklet.type.body, color = Tracklet.colors.text, modifier = Modifier.weight(1f))
        WordButton(unblock, onUnblock)
    }
}

internal fun LazyListScope.divider(after: String) {
    item(key = "after-$after") { HorizontalDivider(color = Tracklet.colors.borderSubtle) }
}
