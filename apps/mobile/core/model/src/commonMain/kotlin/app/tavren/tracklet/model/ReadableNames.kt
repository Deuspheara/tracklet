package app.tavren.tracklet.model

/** What the server calls a person whose account was erased (crates/server/src/erase.rs). */
const val DELETED_NAME = "Deleted user"

/** The server's name for an erased account, said in the reader's language; any other name is left as it is. */
class ReadableNames(private val deletedUser: () -> String = { DELETED_NAME }) {
    fun name(sent: String): String = if (sent == DELETED_NAME) deletedUser() else sent

    fun directory(read: Directory): Directory = read.copy(people = read.people.map { it.copy(name = name(it.name)) })

    /** The page's history carries names of its own, beside those of the directory. */
    fun detail(read: IssueDetail): IssueDetail = read.copy(
        activity = read.activity.map { change ->
            val named = change.copy(actorName = name(change.actorName))
            // An assignment is recorded by the names of the people; other values are not names.
            if (change.field != "assignee_id") return@map named
            named.copy(from = change.from?.let(::name), to = change.to?.let(::name))
        },
        descriptionVersions = read.descriptionVersions.map(::version)
    )

    fun version(read: DescriptionVersionDetail): DescriptionVersionDetail = read.copy(version = version(read.version))

    /** The headings of a list split by `by`, which are people's names when it is by assignee. */
    fun groups(read: List<IssueGroup>, by: Grouping): List<IssueGroup> =
        if (by == Grouping.Assignee) read.map { it.copy(name = name(it.name)) } else read

    fun insights(read: Insights, by: Grouping, segment: Grouping?): Insights = read.copy(
        bars = if (by == Grouping.Assignee) read.bars.map { it.copy(name = name(it.name)) } else read.bars,
        segments = if (segment == Grouping.Assignee) {
            read.segments.map { it.copy(name = name(it.name)) }
        } else {
            read.segments
        }
    )

    /** The agent's cards name people as the server does. */
    fun chat(read: AgentChat): AgentChat = read.copy(
        turns = read.turns.map { it.copy(blocks = it.blocks.map(::block), live = it.live.map(::block)) }
    )

    private fun block(read: AgentBlock): AgentBlock = if (read is AgentBlock.Tool) {
        read.copy(
            approval = read.approval?.let { it.copy(requestedName = it.requestedName?.let(::name)) },
            result = read.result?.let(::result)
        )
    } else {
        read
    }

    private fun result(read: AgentResult): AgentResult = when (read) {
        is AgentResult.Issues -> read.copy(issues = read.issues.map { it.copy(assignee = it.assignee?.let(::name)) })
        is AgentResult.Names -> read.copy(names = read.names.map(::name))
        is AgentResult.Projects -> read
    }

    private fun version(read: DescriptionVersion) = read.copy(authorName = name(read.authorName))
}
