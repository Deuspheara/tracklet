package app.tavren.tracklet.feature.issues.describe

import app.tavren.tracklet.designsystem.TrackletTheme
import app.tavren.tracklet.model.Description
import app.tavren.tracklet.model.Failure
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.paragraphs
import app.tavren.tracklet.testing.ScreenshotSuite
import app.tavren.tracklet.testing.screenshot
import kotlin.test.Test

private object NoDescriptionActions : DescriptionActions {
    override fun type(text: String) = Unit
    override fun mention(person: Person) = Unit
    override fun save() = Unit
    override fun replaceTheirs() = Unit
    override fun takeTheirs() = Unit
    override fun discard() = Unit
    override fun close() = Unit
}

class DescriptionScreenshotTest : ScreenshotSuite() {
    private val written = "## Why\nBecause it matters to @Gr\n- the inbox\n[ ] the search\n[x] sign-in"
    private val people = listOf(Person("g", "Grace Hopper", "#c97c3d", isAgent = false))

    private fun capture(name: String, state: DescriptionState, dark: Boolean = false) = screenshot("describe-$name") {
        TrackletTheme(dark = dark) { DescriptionContent(state, NoDescriptionActions) }
    }

    @Test
    fun editing() = capture("editing", DescriptionState(written, people))

    @Test
    fun editingDark() = capture("editing-dark", DescriptionState(written, people), dark = true)

    @Test
    fun restored() = capture("restored", DescriptionState("half a thought", restored = true))

    @Test
    fun conflict() = capture(
        "conflict",
        DescriptionState(written, theirs = Description(paragraphs("Someone else's words."), "v2"))
    )

    @Test
    fun notSaved() = capture("not-saved", DescriptionState(written, failure = Failure.Unreachable))
}
