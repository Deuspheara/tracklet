/** The quick look at an issue that Space gives on a wide window: the facts, and Enter to open it. */
package app.tavren.tracklet.feature.issues.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.tavren.tracklet.designsystem.ModalCard
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.model.Directory
import app.tavren.tracklet.model.Issue
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.presentation.formatDay

/** What a quick look says of `issue`, line by line: a name and its value. */
internal fun peekFacts(issue: Issue, directory: Directory?): List<Pair<String, String>> = listOfNotNull(
    directory?.state(issue.stateId)?.let { "Status" to it.name },
    "Priority" to if (issue.priority == Priority.None) "None" else issue.priority.name,
    directory?.person(issue.assigneeId)?.let { "Assignee" to it.name },
    directory?.project(issue.projectId)?.let { "Project" to it.name },
    issue.labelIds.mapNotNull { directory?.label(it)?.name }.takeIf { it.isNotEmpty() }
        ?.let { "Labels" to it.joinToString(", ") },
    issue.dueOn?.let { "Due" to formatDay(it) },
    issue.estimate?.let { "Estimate" to it.toString() },
    issue.subIssues.takeIf { it.total > 0 }?.let { "Sub-issues" to "${it.done} of ${it.total}" }
)

@Composable
internal fun PeekCard(issue: Issue, directory: Directory?, onOpen: () -> Unit, onClose: () -> Unit) {
    ModalCard(issue.identifier.ifEmpty { "Issue" }, onClose, width = 480.dp) {
        Column(Modifier.padding(horizontal = Space.lg), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
            Text(issue.title, style = Tracklet.type.bodyStrong, color = Tracklet.colors.text)
            peekFacts(issue, directory).forEach { (name, value) ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.md)) {
                    Text(
                        name,
                        Modifier.weight(0.35f),
                        style = Tracklet.type.secondary,
                        color = Tracklet.colors.textTertiary
                    )
                    Text(value, Modifier.weight(0.65f), style = Tracklet.type.secondary, color = Tracklet.colors.text)
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                WordButton("Open", onOpen)
            }
        }
    }
}
