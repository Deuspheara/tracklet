package app.tavren.tracklet.designsystem

import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DelegatingNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateDraw
import app.tavren.tracklet.designsystem.generated.TrackletColors
import kotlinx.coroutines.launch

/**
 * What a press looks like: Material's ripple. On a laptop whatever can be pressed is also filled
 * while the pointer is over it, as the ripple's own hover is too faint to see on our surfaces.
 */
@Composable
internal fun pressIndication(colors: TrackletColors): IndicationNodeFactory =
    Press(ripple(color = colors.text), colors.rowHover)

/** The ripple alone, for a row that draws its own hover with [rowMarks]. */
@Composable
fun markedIndication(): IndicationNodeFactory = ripple(color = Tracklet.colors.text)

private data class Press(private val ripple: IndicationNodeFactory, private val hover: Color) :
    IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode =
        PressNode(interactionSource, ripple.create(interactionSource), hover)
}

private class PressNode(
    private val interactions: InteractionSource,
    ripple: DelegatableNode,
    private val hover: Color
) : DelegatingNode(),
    DrawModifierNode,
    CompositionLocalConsumerModifierNode {
    private var hovered = false

    init {
        delegate(ripple)
    }

    override fun onAttach() {
        coroutineScope.launch {
            interactions.interactions.collect {
                if (it is HoverInteraction) {
                    hovered = it is HoverInteraction.Enter
                    invalidateDraw()
                }
            }
        }
    }

    override fun ContentDrawScope.draw() {
        // Under the content, and not while the keyboard is what is used.
        if (hovered && currentValueOf(LocalLook) == Look.Desktop && !currentValueOf(LocalInputModality).keyboard) {
            drawRect(hover)
        }
        drawContent()
    }
}
