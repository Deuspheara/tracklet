package app.tavren.tracklet.model

import android.os.LocaleList
import java.util.Locale

// Tests on the JVM have no list of languages, only the one.
actual fun deviceLanguages(): List<String> = runCatching {
    val list = LocaleList.getDefault()
    List(list.size()) { list[it].language }
}.getOrNull()?.takeIf { it.isNotEmpty() } ?: listOf(Locale.getDefault().language)
