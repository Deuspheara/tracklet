package app.tavren.tracklet.designsystem

import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp

private val NarrowestColumn = 72.dp
private val WidestColumn = 220.dp

/**
 * A grid as wide as its words ask, scrolled sideways when the screen is narrower. `cell` draws
 * one cell of `rows` by `columns`.
 */
@Composable
internal fun Grid(rows: Int, columns: Int, cell: @Composable (row: Int, column: Int) -> Unit) {
    val border = Tracklet.colors.borderSubtle
    Box(Modifier.horizontalScroll(rememberScrollState())) {
        Layout(
            content = {
                repeat(rows) { row ->
                    repeat(columns) { column ->
                        Box(
                            Modifier.border(0.5.dp, border).padding(horizontal = Space.sm, vertical = Space.xs)
                        ) { cell(row, column) }
                    }
                }
            },
            modifier = Modifier.border(0.5.dp, border, RoundedCornerShape(2.dp))
        ) { cells, _ ->
            val narrowest = NarrowestColumn.roundToPx()
            val widest = WidestColumn.roundToPx()
            // Each column takes what its widest cell needs, within bounds; each row its tallest.
            val widths = IntArray(columns) { column ->
                (0 until rows).maxOf { row ->
                    cells[row * columns + column].maxIntrinsicWidth(Constraints.Infinity)
                }.coerceIn(narrowest, widest)
            }
            val heights = IntArray(rows) { row ->
                (0 until columns).maxOf { column -> cells[row * columns + column].minIntrinsicHeight(widths[column]) }
            }
            val placed = cells.mapIndexed { index, measurable ->
                measurable.measure(Constraints.fixed(widths[index % columns], heights[index / columns]))
            }
            layout(widths.sum(), heights.sum()) {
                var y = 0
                repeat(rows) { row ->
                    var x = 0
                    repeat(columns) { column ->
                        placed[row * columns + column].place(x, y)
                        x += widths[column]
                    }
                    y += heights[row]
                }
            }
        }
    }
}
