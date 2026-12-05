/**
 * The command palette's order and search, the desktop app's (`crates/desktop/src/app/actions/palette.rs`):
 * the page's own commands first, then the issue's actions when an issue is in front, then the rest;
 * typed words keep the entries they match, best first, eight at most. Issues found by the local
 * full-text search are added after these by the caller, as on the desktop.
 */
package app.tavren.tracklet.presentation.palette

/** Where an entry comes from, which decides its place before any words are typed. */
enum class PaletteGroup {
    /** The commands of the page in front: its project or initiative. */
    Page,

    /** An action on the issues in front: status, assign, archive… */
    IssueAction,

    /** Anything else: going somewhere, creating, a project or a view by name. */
    Other
}

/** One entry; `id` is the caller's, given back when the entry is chosen. */
data class PaletteEntry(val id: String, val title: String, val group: PaletteGroup, val hint: String = "")

/** At most this many entries are shown, issues found aside. */
const val PALETTE_SHOWN = 8

/**
 * The entries to show for `query`, in order. `issueInFront` when the palette acts on issues, which
 * puts their actions ahead of the other entries.
 */
fun paletteResults(entries: List<PaletteEntry>, query: String, issueInFront: Boolean): List<PaletteEntry> {
    val page = entries.filter { it.group == PaletteGroup.Page }
    val rest = entries.filter { it.group != PaletteGroup.Page }
    val ordered = page + if (issueInFront) rest.sortedBy { it.group != PaletteGroup.IssueAction } else rest
    val words = query.trim().lowercase()
    if (words.isEmpty()) return ordered.take(PALETTE_SHOWN)
    return ordered.mapNotNull { entry -> fuzzyScore(entry.title.lowercase(), words)?.let { entry to it } }
        .sortedByDescending { it.second }
        .take(PALETTE_SHOWN)
        .map { it.first }
}

/**
 * How well `pattern` matches `text`, both lower case: null unless every character of `pattern` is
 * in `text` in order. Close to the desktop's matcher (skim): matched characters score, more when
 * they follow each other or start a word, and gaps cost. The best placement of the characters is
 * the one scored.
 */
fun fuzzyScore(text: String, pattern: String): Int? {
    if (pattern.isEmpty()) return 0
    if (pattern.length > text.length) return null
    // best[j]: the best score with the pattern's characters so far placed, the last one at j.
    // Titles are short, so every earlier place is looked at.
    var best: Array<Int?> = Array(text.length) { j ->
        if (text[j] == pattern[0]) charScore(text, j) - LEADING * j else null
    }
    for (i in 1 until pattern.length) {
        val previous = best
        best = Array(text.length) { j ->
            if (text[j] != pattern[i]) return@Array null
            val from = (0 until j).mapNotNull { k ->
                val score = previous[k] ?: return@mapNotNull null
                val gap = j - k - 1
                if (gap == 0) score + CONSECUTIVE else score - GAP_OPEN - GAP_EXTEND * (gap - 1)
            }.maxOrNull() ?: return@Array null
            from + charScore(text, j)
        }
    }
    return best.filterNotNull().maxOrNull()
}

private const val MATCH = 16
private const val CONSECUTIVE = 8
private const val WORD_START = 8
private const val GAP_OPEN = 3
private const val GAP_EXTEND = 1
private const val LEADING = 1

private fun charScore(text: String, at: Int): Int {
    val before = text.getOrNull(at - 1)
    return if (before == null || !before.isLetterOrDigit()) MATCH + WORD_START else MATCH
}
