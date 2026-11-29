/** A team's estimate scale: which values are offered and how they read, as the other apps. */
package app.tavren.tracklet.presentation

private const val LINEAR = 1
private const val TSHIRT = 2

private val sizes = listOf("XS", "S", "M", "L", "XL")

fun estimateChoices(scale: Int): List<Int> =
    if (scale == LINEAR || scale == TSHIRT) listOf(1, 2, 3, 4, 5) else listOf(1, 2, 3, 5, 8, 13)

/** "5 points", "1 point" or "M". */
fun estimateLabel(value: Int, scale: Int): String = (if (scale == TSHIRT) sizes.getOrNull(value - 1) else null)
    ?: if (value == 1) "1 point" else "$value points"
