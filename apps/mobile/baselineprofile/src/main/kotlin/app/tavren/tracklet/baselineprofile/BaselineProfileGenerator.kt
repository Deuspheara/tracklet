package app.tavren.tracklet.baselineprofile

import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BaselineProfileGenerator {
    @get:Rule
    val rule = BaselineProfileRule()

    /** Also laid first in the dex files: keep it to what a start runs. */
    @Test
    fun startup() = rule.collect(APP, includeInStartupProfile = true) {
        pressHome()
        start()
    }

    @Test
    fun use() = rule.collect(APP) {
        pressHome()
        start()
        openTeamList()
        scrollList()
        openIssueAndBack()
        search()
    }
}
