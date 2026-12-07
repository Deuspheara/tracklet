package app.tavren.tracklet.feature.issues

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.feature.issues.documents.DocumentEdit
import app.tavren.tracklet.feature.issues.documents.DocumentsActions
import app.tavren.tracklet.feature.issues.documents.DocumentsContent
import app.tavren.tracklet.feature.issues.documents.DocumentsState
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Document
import app.tavren.tracklet.model.Line
import app.tavren.tracklet.model.LineKind
import app.tavren.tracklet.model.Span
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

/** TRK-252: documents, wide windows. */
class DocumentsScreenshotTest : ScreenshotSuite() {
    private fun line(kind: LineKind, words: String) = Line(kind, listOf(Span(words)))

    private val text = Description(
        listOf(
            line(LineKind.Heading2, "Goal"),
            line(LineKind.Paragraph, "Move the storefront to the new checkout before the holiday freeze."),
            line(LineKind.Bullet, "Pay with a saved card"),
            line(LineKind.Bullet, "Delivery slots in the cart"),
            line(LineKind.Heading2, "Risks"),
            line(LineKind.Paragraph, "The payment provider needs a week to review the new flow.")
        ),
        "v1"
    )

    private val checkout = Document("a", "Checkout plan", "t", createdAt = 1_796_000_000_000, text = text)

    private val state = DocumentsState(
        documents = listOf(
            checkout,
            Document("b", "Release notes", null, createdAt = 1_795_000_000_000),
            Document("c", "Bug report", "t", createdAt = 1_794_000_000_000, template = true)
        ),
        teams = mapOf("t" to "Boutique", "u" to "Studio"),
        loading = false
    )

    @Composable
    private fun Window(look: Look, dark: Boolean, state: DocumentsState) {
        TrackletTheme(dark = dark) {
            CompositionLocalProvider(LocalLook provides look) { DocumentsContent(state, DocumentsActions()) }
        }
    }

    @Test
    fun list() = screenshot("documents-list-1000", width = 1000, height = 420) { Window(Look.Material, false, state) }

    @Test
    fun page() = screenshot("documents-page-1000", width = 1000, height = 620) {
        Window(Look.Material, false, state.copy(open = "a"))
    }

    @Test
    fun pageDark() = screenshot("documents-page-dark-1000", width = 1000, height = 620) {
        Window(Look.Desktop, true, state.copy(open = "a"))
    }

    @Test
    fun writing() = screenshot("documents-edit-1000", width = 1000, height = 620) {
        Window(
            Look.Material,
            false,
            state.copy(open = "a", edit = DocumentEdit("Checkout plan", "## Goal\nMove the storefront", checkout))
        )
    }

    @Test
    fun conflict() = screenshot("documents-conflict-1000", width = 1000, height = 620) {
        Window(
            Look.Material,
            false,
            state.copy(open = "a", edit = DocumentEdit("Checkout plan", "Mine", checkout, conflict = true))
        )
    }

    @Test
    fun empty() = screenshot("documents-empty-1000", width = 1000, height = 320) {
        Window(Look.Material, false, DocumentsState(loading = false))
    }
}
