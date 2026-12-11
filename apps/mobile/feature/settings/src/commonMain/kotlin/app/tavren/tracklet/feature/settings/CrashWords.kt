/** What the settings say about crash reports, the same on both phones (docs/sentry.md). */
package app.tavren.tracklet.feature.settings

import app.tavren.tracklet.presentation.SharedWords

object CrashWords {
    val toggle: String get() = SharedWords.crashSwitch
    val note: String get() = SharedWords.crashNote
}
