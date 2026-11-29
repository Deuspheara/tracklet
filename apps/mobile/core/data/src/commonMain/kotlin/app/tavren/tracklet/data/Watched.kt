package app.tavren.tracklet.data

import app.tavren.tracklet.model.IssueQuery

/** The lists and issue pages on screen now: what a change is fetched again for. */
class Watched {
    private val lists = Counted<IssueQuery>()
    private val details = Counted<String>()
    private val answers = Counted<suspend () -> Unit>()

    internal fun add(query: IssueQuery) = lists.add(query.key, query)

    internal fun remove(query: IssueQuery) = lists.remove(query.key)

    internal fun lists(): List<IssueQuery> = lists.all()

    /** An issue's page, by the id or identifier it was asked with. */
    internal fun addDetail(name: String) = details.add(name, name)

    internal fun removeDetail(name: String) = details.remove(name)

    internal fun details(): List<String> = details.all()

    /** Another answer on screen, by its name, with how to ask for it again. */
    internal fun addAnswer(name: String, again: suspend () -> Unit) = answers.add(name, again)

    internal fun removeAnswer(name: String) = answers.remove(name)

    internal fun answers(): List<suspend () -> Unit> = answers.all()
}

/** Things held as long as someone holds them. */
private class Counted<T> {
    private val held = mutableMapOf<String, Pair<T, Int>>()

    fun add(key: String, value: T) {
        held[key] = value to (held[key]?.second ?: 0) + 1
    }

    fun remove(key: String) {
        val (value, count) = held[key] ?: return
        if (count > 1) held[key] = value to count - 1 else held.remove(key)
    }

    fun all(): List<T> = held.values.map { it.first }
}
