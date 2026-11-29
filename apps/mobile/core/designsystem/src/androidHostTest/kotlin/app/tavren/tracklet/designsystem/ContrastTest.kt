package app.tavren.tracklet.designsystem

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import app.tavren.tracklet.designsystem.generated.DarkColors
import app.tavren.tracklet.designsystem.generated.LightColors
import app.tavren.tracklet.designsystem.generated.TrackletColors
import kotlin.math.roundToInt
import kotlin.test.Test
import kotlin.test.assertEquals

/** What WCAG asks of words (AA), and of large ones and of glyphs. */
private const val WORDS = 4.5
private const val GLYPHS = 3.0

private fun contrast(ink: Color, ground: Color): Double {
    val over = ink.compositeOver(ground)
    val (light, dark) = listOf(over.luminance(), ground.luminance()).sortedDescending()
    return (light + 0.05) / (dark + 0.05)
}

/** Each use of a colour for something that must be read, and how much it must stand out. */
private fun TrackletColors.uses(): List<Triple<String, Color, Double>> = listOf(
    Triple("text", text, WORDS),
    Triple("textSecondary", textSecondary, WORDS),
    Triple("textTertiary", textTertiary, WORDS),
    Triple("accent", accent, GLYPHS),
    Triple("danger", danger, GLYPHS)
)

private fun TrackletColors.faint(theme: String): List<String> =
    listOf("canvas" to canvas, "popover" to popover).flatMap { (ground, behind) ->
        uses().mapNotNull { (name, ink, needed) ->
            val found = contrast(ink, behind)
            val said = (found * 10).roundToInt() / 10.0
            "$theme $name on $ground is $said".takeIf { found < needed }
        }
    }

class ContrastTest {
    @Test
    fun whatMustBeReadStandsOutEnoughInBothThemes() {
        assertEquals(emptyList(), LightColors.faint("light") + DarkColors.faint("dark"))
    }
}
