package app.tavren.tracklet.designsystem

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.model.AvatarLook
import app.tavren.tracklet.model.Person

/**
 * A person's avatar: their character and face on their colour. A circle for people, a rounded square
 * for agents. `name` is what a screen reader says.
 */
@Composable
fun Avatar(person: Person, modifier: Modifier = Modifier, size: Dp = 24.dp) {
    CompanionAvatar(person.look, person.color, person.isAgent, person.name, modifier, size)
}

/** The avatar as it is drawn from its parts, which the picker shows before anything is saved. */
@Composable
fun CompanionAvatar(
    look: AvatarLook,
    color: String,
    agent: Boolean,
    name: String,
    modifier: Modifier = Modifier,
    size: Dp = 24.dp
) {
    val hue = remember(color) { hueOf(colorOf(color)) }
    val paths = remember(look) { CompanionPaths.of(look) }
    Canvas(
        modifier
            .size(size)
            .clip(if (agent) RoundedCornerShape(size * 0.28f) else CircleShape)
            .clearAndSetSemantics { contentDescription = name }
    ) {
        drawRect(Color.hsl(hue, 0.80f, 0.88f))
        scale(this.size.width / ART, Offset.Zero) {
            drawPath(paths.body, Color.hsl(hue, 0.72f, 0.62f))
            paths.face.forEach { part ->
                val ink = if (part.white) Color.White else FACE_INK
                if (part.stroked) {
                    drawPath(part.path, ink, style = Stroke(6f, cap = StrokeCap.Round))
                } else {
                    drawPath(part.path, ink)
                }
            }
        }
    }
}

/**
 * A project's mark: its icon, white on a tile of its colour. `name` is what a screen reader says;
 * leave it null when the project's name is written beside it.
 */
@Composable
fun ProjectMark(icon: String, color: String, modifier: Modifier = Modifier, size: Dp = 20.dp, name: String? = null) {
    // A project without a colour is drawn in a neutral one.
    val hue = remember(color) { if (color.length == HEX) hueOf(colorOf(color)) else NEUTRAL_HUE }
    val saturation = if (color.length == HEX) 1f else 0.2f
    val path = remember(icon) { CompanionPaths.icon(icon) }
    val semantics = if (name == null) {
        Modifier.clearAndSetSemantics {}
    } else {
        Modifier.clearAndSetSemantics {
            contentDescription = name
        }
    }
    Box(
        modifier
            .size(size)
            .clip(RoundedCornerShape(size * 0.3f))
            .then(semantics)
    ) {
        Canvas(Modifier.size(size)) {
            drawRect(
                Brush.linearGradient(
                    listOf(
                        Color.hsl(hue, 0.78f * saturation, 0.63f),
                        Color.hsl((hue + 18f) % 360f, 0.70f * saturation, 0.48f)
                    ),
                    start = Offset.Zero,
                    end = Offset(this.size.width, this.size.height)
                )
            )
            val glyph = this.size.width * ICON_SHARE
            translate((this.size.width - glyph) / 2, (this.size.height - glyph) / 2) {
                scale(glyph / ICON_ART, Offset.Zero) { drawPath(path, Color.White) }
            }
        }
    }
}

/** The hue of a colour, in degrees. */
internal fun hueOf(color: Color): Float {
    val (r, g, b) = Triple(color.red, color.green, color.blue)
    val high = maxOf(r, g, b)
    val chroma = high - minOf(r, g, b)
    if (chroma == 0f) return 0f
    val sixth = when (high) {
        r -> ((g - b) / chroma).mod(6f)
        g -> (b - r) / chroma + 2
        else -> (r - g) / chroma + 4
    }
    return sixth * 60f
}

private const val HEX = 7
private const val NEUTRAL_HUE = 230f
private const val ART = 100f
private const val ICON_ART = 256f

/** The icon's share of the tile, as the design has it: 33 on 48. */
private const val ICON_SHARE = 0.6875f
private val FACE_INK = Color(0xFF1D1B26)

private class FacePart(val path: Path, val stroked: Boolean, val white: Boolean)

private class Drawn(val body: Path, val face: List<FacePart>)

/** The drawings as paths, parsed once. Words the app does not know draw the first of their kind. */
private object CompanionPaths {
    private val bodies = HashMap<String, Path>()
    private val faces = HashMap<String, List<FacePart>>()
    private val icons = HashMap<String, Path>()

    fun of(look: AvatarLook): Drawn = Drawn(body(look.character), face(look.face))

    private fun body(word: String): Path = synchronized(bodies) {
        bodies.getOrPut(word) { parse(CompanionArt.bodies[word] ?: CompanionArt.bodies.getValue("cat")) }
    }

    private fun face(word: String): List<FacePart> = synchronized(faces) {
        faces.getOrPut(word) {
            (CompanionArt.faces[word] ?: CompanionArt.faces.getValue("wink")).map {
                FacePart(parse(it.path), it.stroked, it.white)
            }
        }
    }

    fun icon(word: String): Path = synchronized(icons) {
        icons.getOrPut(word) { parse(CompanionArt.icons[word] ?: CompanionArt.icons.getValue("star")) }
    }

    private fun parse(data: String): Path = PathParser().parsePathString(data).toPath()
}
