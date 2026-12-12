package app.tavren.tracklet.presentation.menu

private const val SLUG_LENGTH = 48

/**
 * The git branch name of an issue, as the desktop makes it with its default pattern,
 * `{user}/{key}-{slug}`: `ada/eng-12-fix-login-bug`. `user` is the reader's name.
 */
fun branchName(user: String, identifier: String, title: String): String {
    val first = user.substringBefore(' ').ifEmpty { "me" }
    return "${slug(first)}/${identifier.lowercase()}-${slug(title)}"
}

private fun slug(words: String): String = words.lowercase()
    .map { if (it in 'a'..'z' || it in '0'..'9') it else '-' }
    .joinToString("")
    .replace(Regex("-+"), "-")
    .trim('-')
    .take(SLUG_LENGTH)
    .trim('-')
