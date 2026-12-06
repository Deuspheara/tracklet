package app.tavren.tracklet.designsystem

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import app.tavren.tracklet.model.Diagram
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.LinkPreview
import app.tavren.tracklet.model.PreviewKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.presentation.TextMedia
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import java.io.ByteArrayOutputStream
import kotlin.test.Test

/** A description with links to providers the server previews, and one it does not. */
class LinkPreviewScreenshotTest : ScreenshotSuite() {
    private val lines = listOf(
        Line(LineKind.Paragraph, listOf(Span("The flows are in https://www.figma.com/design/a/Onboarding."))),
        Line(
            LineKind.Paragraph,
            listOf(Span("Walkthrough: "), Span("the recording", link = "https://www.loom.com/share/b"))
        ),
        Line(LineKind.Paragraph, listOf(Span("Board: https://miro.com/app/board/c and https://example.com/d")))
    )

    private val previews = mapOf(
        "https://www.figma.com/design/a/Onboarding" to
            LinkPreview("a", "figma", "Figma", PreviewKind.Design, "Onboarding flows", "Ada Lovelace", true),
        "https://www.loom.com/share/b" to
            LinkPreview("b", "loom", "Loom", PreviewKind.Video, "Walkthrough of the new inbox", "Grace", false),
        "https://miro.com/app/board/c" to LinkPreview("c", "miro", "Miro", PreviewKind.Board, null, null, false)
    )

    /** A picture standing in for a thumbnail: two blocks of colour. */
    private val picture: ByteArray = run {
        val bitmap = Bitmap.createBitmap(192, 112, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(0xFF5E6AD2.toInt())
        canvas.drawRect(96f, 0f, 192f, 112f, Paint().apply { color = 0xFFF2C94C.toInt() })
        ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private val media = object : TextMedia {
        override suspend fun address(link: String): String? = null

        override suspend fun diagram(source: String): Diagram? = null

        override suspend fun preview(link: String): LinkPreview? = previews[link]

        override suspend fun thumbnail(previewId: String): ByteArray? = picture.takeIf { previewId == "a" }
    }

    private fun capture(name: String, dark: Boolean) = screenshot(name, height = 420) {
        TrackletTheme(dark = dark) {
            Screen {
                CompositionLocalProvider(LocalTextMedia provides media) {
                    Column(Modifier.padding(Space.screen)) {
                        RichText(lines)
                        LinkPreviews(lines, Modifier.padding(top = Space.sm))
                    }
                }
            }
        }
    }

    @Test
    fun light() = capture("link-previews", dark = false)

    @Test
    fun dark() = capture("link-previews-dark", dark = true)
}
