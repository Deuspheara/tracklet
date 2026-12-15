package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.deviceLanguages

/** Which of [LANGUAGES] to speak: the first the device asks for, else English. */
internal fun speaking(wanted: List<String>): Int =
    wanted.firstNotNullOfOrNull { code -> LANGUAGES.indexOf(code).takeIf { it >= 0 } } ?: 0

/** The one of `texts`, given in the order of [LANGUAGES], that the device asks for. */
internal fun spoken(vararg texts: String): String = texts[speaking(deviceLanguages())]

/** Whether the words are said in English, the language the server writes in. */
internal fun speaksEnglish(): Boolean = LANGUAGES[speaking(deviceLanguages())] == "en"

/** The form of a counted text: French says none as it says one. */
internal fun counted(count: Int, one: List<String>, other: List<String>): String {
    val at = speaking(deviceLanguages())
    val single = if (LANGUAGES[at] == "fr") count < 2 else count == 1
    return if (single) one[at] else other[at]
}
