// Generated from assets/icon.svg by apps/mobile/scripts/gen_design.py. Do not edit.
package app.tavren.tracklet.designsystem.generated

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/** The app's icon, drawn in its own colours. */
val TrackletLogo: ImageVector by lazy {
    val side = 824f
    ImageVector.Builder("TrackletLogo", 128.dp, 128.dp, side, side).apply {
        addPath(
            PathParser().parsePathString("M186 0H638A186 186 0 0 1 824 186V638A186 186 0 0 1 638 824H186A186 186 0 0 1 0 638V186A186 186 0 0 1 186 0Z").toNodes(),
            fill = Brush.linearGradient(
                listOf(Color(0xFF757AE6), Color(0xFF4A4FC4)),
                start = Offset.Zero,
                end = Offset(0f, side),
            ),
        )
        fun mark(path: String, alpha: Float) =
            addPath(PathParser().parsePathString(path).toNodes(), fill = SolidColor(Color.White), fillAlpha = alpha)
        mark("M220 220H604A48 48 0 0 1 652 268V268A48 48 0 0 1 604 316H220A48 48 0 0 1 172 268V268A48 48 0 0 1 220 220Z", 1f)
        mark("M220 364H484A48 48 0 0 1 532 412V412A48 48 0 0 1 484 460H220A48 48 0 0 1 172 412V412A48 48 0 0 1 220 364Z", 0.72f)
        mark("M220 508H356A48 48 0 0 1 404 556V556A48 48 0 0 1 356 604H220A48 48 0 0 1 172 556V556A48 48 0 0 1 220 508Z", 0.46f)
        mark("M556 484H556A72 72 0 0 1 628 556V556A72 72 0 0 1 556 628H556A72 72 0 0 1 484 556V556A72 72 0 0 1 556 484Z", 1f)
    }.build()
}
