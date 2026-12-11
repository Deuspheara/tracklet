package app.tavren.tracklet.model

import kotlinx.serialization.Serializable

/** The order is the server's numbering. */
@Serializable
enum class Priority { None, Urgent, High, Medium, Low }

/** An issue as a list shows it. Times are milliseconds, days are counted since 1970-01-01. */
@Serializable
data class Issue(
    val id: String,
    /** Such as `ENG-12`; empty until the server has numbered a new issue. */
    val identifier: String,
    val title: String,
    val teamId: String,
    val stateId: String,
    val priority: Priority,
    val assigneeId: String? = null,
    /** The agent the issue is handed to. */
    val delegateId: String? = null,
    val creatorId: String = "",
    val labelIds: List<String> = emptyList(),
    val projectId: String? = null,
    val cycleId: String? = null,
    val milestoneId: String? = null,
    val estimate: Int? = null,
    val dueOn: Long? = null,
    val parentId: String? = null,
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    val subIssues: Progress = Progress()
)

/** How many of a set of things are finished. */
@Serializable
data class Progress(val done: Int = 0, val total: Int = 0)

/** A heading of a listed result, as the server groups it. */
@Serializable
data class IssueGroup(
    val name: String,
    val stateIds: List<String>,
    val count: Int,
    /** The priority's number or the id its issues have; null for statuses and for "none". */
    val value: String? = null
)

/** One page of a list, with the headings of the whole result. */
data class IssuePage(val issues: List<Issue>, val groups: List<IssueGroup>, val total: Int, val nextCursor: String?)

/** The three lists of "My issues". */
enum class MyIssuesFilter { Assigned, Created, Subscribed }

/** The filter of a saved view, as the server stores it. */
data class SavedFilter(val viewId: String, val json: String)

/** Which issues a list asks for. */
data class IssueQuery(
    val assignee: String? = null,
    val creator: String? = null,
    val subscribed: Boolean = false,
    val team: String? = null,
    val project: String? = null,
    /** The issues of one cycle. */
    val cycle: String? = null,
    /** Words to be found in the title, identifier, description or a comment. */
    val text: String? = null,
    /** A saved view, whose own filter says what is listed. */
    val saved: SavedFilter? = null,
    val view: ListView = ListView(),
    val filter: IssueFilter = IssueFilter()
) {
    /** Names this question among the answers kept. */
    val key: String
        get() = listOfNotNull(
            assignee?.let { "assignee=$it" },
            creator?.let { "creator=$it" },
            "subscribed".takeIf { subscribed },
            team?.let { "team=$it" },
            project?.let { "project=$it" },
            cycle?.let { "cycle=$it" },
            text?.let { "text=$it" },
            // A filter changed elsewhere is another question: its old answer is not shown for it.
            saved?.let { "saved=${it.viewId},${it.json.hashCode()}" },
            view.takeIf { it != ListView() }?.let {
                "view=${it.grouping},${it.ordering},${it.completed},${it.subIssues}"
            },
            filter.takeIf { !it.isEmpty }?.let { narrowed ->
                listOf(
                    narrowed.statuses.map { it.name }.sorted(),
                    narrowed.priorities.map { it.name }.sorted(),
                    narrowed.labelIds.sorted(),
                    narrowed.projectIds.sorted(),
                    narrowed.assigneeIds.sorted()
                ).joinToString(";", prefix = "filter=") { it.joinToString(",") }
            }
        ).joinToString("&")

    companion object {
        fun mine(filter: MyIssuesFilter, me: String): IssueQuery = when (filter) {
            MyIssuesFilter.Assigned -> IssueQuery(assignee = me)
            MyIssuesFilter.Created -> IssueQuery(creator = me)
            MyIssuesFilter.Subscribed -> IssueQuery(subscribed = true)
        }
    }
}

/**
 * What a new issue starts with. `id` is chosen here, so that the issue can be shown, and filed
 * once, before the server has it. The description is plain text, one paragraph per line.
 */
@Serializable
data class NewIssue(
    val teamId: String,
    val title: String,
    val description: String = "",
    val id: String = "",
    val stateId: String? = null,
    val priority: Priority = Priority.None,
    val assigneeId: String? = null,
    val delegateId: String? = null,
    val labelIds: List<String> = emptyList(),
    val projectId: String? = null,
    val parentId: String? = null,
    val estimate: Int? = null,
    val dueOn: Long? = null,
    /** The description as rich text, which stands for the plain one when it says something. */
    val lines: List<Line> = emptyList(),
    /** The titles of sub-issues to file with it. */
    val subIssues: List<String> = emptyList()
)
