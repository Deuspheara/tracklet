package app.tavren.tracklet.model

import platform.Foundation.NSBundle

// What the system picked for the app's own strings, so the two never disagree.
actual fun deviceLanguages(): List<String> =
    NSBundle.mainBundle.preferredLocalizations.map { it.toString().substringBefore('-') }
