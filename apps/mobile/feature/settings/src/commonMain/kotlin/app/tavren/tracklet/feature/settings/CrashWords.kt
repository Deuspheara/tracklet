/** What the settings say about crash reports, the same on both phones (docs/sentry.md). */
package app.tavren.tracklet.feature.settings

object CrashWords {
    const val SWITCH = "Send crash reports"
    const val NOTE = "When the app crashes, what went wrong goes to Tracklet's makers through Sentry, with " +
        "email addresses, links, keys and quoted text taken out. It does not go to your server."
}
