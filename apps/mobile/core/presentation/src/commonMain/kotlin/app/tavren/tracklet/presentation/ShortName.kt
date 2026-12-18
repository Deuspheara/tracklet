package app.tavren.tracklet.presentation

/** A person's first name, as a chip says it. The words for a deleted account are not a name to cut. */
fun shortName(name: String): String = if (name == SharedWords.deleteDeletedUser) name else name.substringBefore(' ')
