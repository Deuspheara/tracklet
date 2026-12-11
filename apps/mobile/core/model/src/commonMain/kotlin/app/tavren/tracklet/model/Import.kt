package app.tavren.tracklet.model

/** What a column of a CSV file can become in an issue. */
enum class ImportColumn(val wire: String) {
    Title("title"),
    Description("description"),
    Status("status"),
    Priority("priority"),
    Estimate("estimate"),
    Assignee("assignee"),
    Labels("labels"),
    Project("project"),
    DueDate("due_date");

    companion object {
        fun of(wire: String?): ImportColumn? = entries.firstOrNull { it.wire == wire }
    }
}

/** A row of the file that cannot be imported, and why. */
data class ImportProblem(val row: Int, val message: String)

/** What the server read of a CSV file, or did with it. `columns` has one place for each header. */
data class ImportReport(
    val headers: List<String>,
    val columns: List<ImportColumn?>,
    val rows: Int,
    /** The rows that can be imported. */
    val ready: Int,
    /** The titles of the first rows. */
    val preview: List<String>,
    val problems: List<ImportProblem>,
    /** Labels the import would make. */
    val newLabels: List<String>,
    /** The issues that were made; empty for a dry run. */
    val created: List<String>
)
