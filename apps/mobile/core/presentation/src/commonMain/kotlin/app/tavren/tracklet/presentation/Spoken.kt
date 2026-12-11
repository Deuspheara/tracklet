package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.deviceLanguages

/** Which of [LANGUAGES] to speak: the first the device asks for, else English. */
internal fun speaking(wanted: List<String>): Int =
    wanted.firstNotNullOfOrNull { code -> LANGUAGES.indexOf(code).takeIf { it >= 0 } } ?: 0

/** The one of `texts`, given in the order of [LANGUAGES], that the device asks for. */
internal fun spoken(vararg texts: String): String = texts[speaking(deviceLanguages())]
