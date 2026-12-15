package app.tavren.tracklet.baselineprofile

import androidx.benchmark.macro.BaselineProfileMode
import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Start and scroll times without the profile and with it, on the same build. */
@RunWith(AndroidJUnit4::class)
class Benchmarks {
    @get:Rule
    val rule = MacrobenchmarkRule()

    @Test
    fun startWithout() = start(CompilationMode.None())

    @Test
    fun startWithProfile() = start(CompilationMode.Partial(BaselineProfileMode.Require))

    @Test
    fun scrollWithout() = scroll(CompilationMode.None())

    @Test
    fun scrollWithProfile() = scroll(CompilationMode.Partial(BaselineProfileMode.Require))

    private fun start(compilation: CompilationMode) = rule.measureRepeated(
        packageName = APP,
        metrics = listOf(StartupTimingMetric()),
        compilationMode = compilation,
        startupMode = StartupMode.COLD,
        iterations = STARTS,
        setupBlock = { pressHome() }
    ) {
        start()
    }

    private fun scroll(compilation: CompilationMode) = rule.measureRepeated(
        packageName = APP,
        metrics = listOf(FrameTimingMetric()),
        compilationMode = compilation,
        iterations = SCROLLS,
        setupBlock = {
            pressHome()
            start()
            openTeamList()
        }
    ) {
        scrollList()
    }

    private companion object {
        const val STARTS = 10
        const val SCROLLS = 5
    }
}
