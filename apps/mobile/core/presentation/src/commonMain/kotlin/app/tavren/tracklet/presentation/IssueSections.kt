/** Issues under their headings, as every list of the apps shows them. */
package app.tavren.tracklet.presentation

import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Grouping
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.IssueGroup
import app.tavren.tracklet.model.Label
import app.tavren.tracklet.model.Person
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.Project
import app.tavren.tracklet.model.StateKind

/** One line of a list, with what it needs to be drawn. */
data class IssueRowState(
    val id: String,
    /** Empty while the server has not numbered a new issue. */
    val identifier: String,
    val title: String,
    val status: StateKind,
    val statusName: String,
    val priority: Priority,
    val assignee: Person?,
    /** Something about it is still waiting to be sent. */
    val waiting: Boolean = false,
    /** Said at the end of a wide window's row. */
    val labels: List<Label> = emptyList(),
    val project: Project? = null,
    val dueOn: Long? = null,
    val creatorId: String = ""
)

/** `key` tells the section from the others, even from one of the same name. */
data class IssueSection(
    val name: String,
    val rows: List<IssueRowState>,
    val key: String = name,
    /** What its issues have: the priority's number or an id; null for statuses and for "none". */
    val value: String? = null,
    /** For a status heading, the statuses it stands for (those of each team that has one of its name). */
    val stateIds: List<String> = emptyList()
)

fun Issue.row(directory: Directory?, waiting: Boolean = false): IssueRowState {
    val state = directory?.state(stateId)
    return IssueRowState(
        id = id,
        identifier = identifier,
        title = title,
        status = state?.kind ?: StateKind.Backlog,
        statusName = state?.name.orEmpty(),
        priority = priority,
        assignee = directory?.person(assigneeId),
        waiting = waiting,
        labels = labelIds.mapNotNull { directory?.label(it) },
        project = directory?.project(projectId),
        dueOn = dueOn,
        creatorId = creatorId
    )
}

/**
 * `issues` under the headings of `groups`, which are those of `grouping`; empty headings are left
 * out. An issue no heading holds (one changed on the phone, say) goes under the heading it would
 * have, added at the end if the server listed none of that name.
 */
fun issueSections(
    issues: List<Issue>,
    groups: List<IssueGroup>,
    directory: Directory?,
    waiting: Set<String> = emptySet(),
    grouping: Grouping = Grouping.Status
): List<IssueSection> {
    if (issues.isEmpty()) return emptyList()
    val sections = LinkedHashMap<String, Pair<String, MutableList<Issue>>>()
    groups.forEach { group -> sections[group.value ?: group.name] = group.name to mutableListOf() }
    // Looked up once for every issue, so that a long list costs no more than its length.
    val byStatus = groups.flatMap { group -> group.stateIds.map { it to (group.value ?: group.name) } }.toMap()
    val byValue = groups.associate { it.value to (it.value ?: it.name) }
    issues.forEach { issue ->
        val listed = when (grouping) {
            Grouping.Status -> byStatus[issue.stateId]

            // The server may give "no priority" no value.
            Grouping.Priority -> byValue[issue.priority.ordinal.toString()]
                ?: byValue[null].takeIf { issue.priority == Priority.None }

            Grouping.Project -> byValue[issue.projectId]

            Grouping.Assignee -> byValue[issue.assigneeId]

            Grouping.Cycle -> byValue[issue.cycleId]

            Grouping.Team -> byValue[issue.teamId]

            Grouping.None -> sections.keys.firstOrNull()
        }
        val key = listed ?: run {
            val name = heading(issue, grouping, directory)
            sections.entries.firstOrNull { it.value.first == name }?.key
                ?: name.also { sections[it] = name to mutableListOf() }
        }
        sections.getValue(key).second.add(issue)
    }
    val byKey = groups.associateBy { it.value ?: it.name }
    return sections.mapNotNull { (key, section) ->
        val (name, held) = section
        val group = byKey[key]
        if (held.isEmpty()) {
            null
        } else {
            IssueSection(
                name,
                held.map { it.row(directory, it.id in waiting) },
                key,
                group?.value,
                group?.stateIds.orEmpty()
            )
        }
    }
}

/** The name of the heading an issue belongs under. */
private fun heading(issue: Issue, grouping: Grouping, directory: Directory?): String = when (grouping) {
    Grouping.Status -> directory?.state(issue.stateId)?.name

    Grouping.Priority -> issue.priority.label()

    Grouping.Project -> if (issue.projectId ==
        null
    ) {
        SharedWords.propertyNoProject
    } else {
        directory?.project(issue.projectId)?.name
    }

    Grouping.Assignee -> if (issue.assigneeId ==
        null
    ) {
        SharedWords.propertyNoAssignee
    } else {
        directory?.person(issue.assigneeId)?.name
    }

    Grouping.Cycle -> if (issue.cycleId == null) SharedWords.propertyNoCycle else directory?.cycle(issue.cycleId)?.title

    Grouping.Team -> directory?.team(issue.teamId)?.name

    Grouping.None -> null
} ?: SharedWords.listIssues

/** Prefix of the key of a section's heading among a list's items. */
const val SECTION_KEY_PREFIX = "section-"

/** The section an item of the list belongs to, from its key: the heading's or a row's. */
fun groupOfKey(sections: List<IssueSection>, key: Any?): String? {
    if (key !is String) return null
    if (key.startsWith(SECTION_KEY_PREFIX)) {
        val group = key.removePrefix(SECTION_KEY_PREFIX)
        return group.takeIf { name -> sections.any { it.key == name } }
    }
    return sections.firstOrNull { section -> section.rows.any { it.id == key } }?.key
}
