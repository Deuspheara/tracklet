/** The steps the agent took: a line each, with what it found, what it waits to do, and undo. */
package app.tavren.tracklet.feature.issues.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.semantics
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.model.AgentApproval
import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentResult

/** `create_issue` as words. */
internal fun String.words() = replace('_', ' ')

/** The most rows one approval may let through with it. */
internal const val MOST_BATCH = 10

/** Why a person is asked, in words. */
internal fun AgentApproval.reason(): String = when (why) {
    "external" -> "It leaves Tracklet"
    "destructive" -> "It removes or closes things"
    "every_write" -> "Every change needs approval here"
    "limit" -> "It passes a write limit"
    "changed" -> "What it touches changed since it was asked"
    else -> "It needs approval"
}

/** The status of a call, in a word. */
internal fun statusWord(status: String): String = when (status) {
    "proposed" -> "Being checked"
    "waiting" -> "Waiting for approval"
    "allowed" -> "Being done"
    else -> status.replaceFirstChar { it.uppercase() }
}

@Composable
internal fun Step(step: AgentBlock.Tool, batch: Int, actions: AgentActions) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Row(
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Space.sm))
                .background(Tracklet.colors.card)
                .padding(Space.sm),
            horizontalArrangement = Arrangement.spacedBy(Space.sm),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                step.summary.ifEmpty { step.name.words() },
                Modifier.weight(1f),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.text,
                maxLines = 2
            )
            Text(
                step.problem ?: statusWord(step.status),
                style = Tracklet.type.caption,
                color = if (step.problem != null) Tracklet.colors.danger else Tracklet.colors.textSecondary
            )
        }
        step.approval?.let { Approval(it, batch, actions) }
        step.result?.let { Result(it) }
        val call = step.call
        if (step.canUndo && call != null) WordButton("Undo", { actions.undo(call) })
    }
}

@Composable
private fun Approval(approval: AgentApproval, batch: Int, actions: AgentActions) {
    val more = batch.coerceIn(0, MOST_BATCH)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md)
            .semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        Text(approval.summary, style = Tracklet.type.body, color = Tracklet.colors.text)
        val forSomeone = approval.requestedName?.let { " · for $it" }.orEmpty()
        Text(
            approval.reason() + forSomeone,
            style = Tracklet.type.caption,
            color = Tracklet.colors.warn
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
            // Nobody approves what they cannot read; refusing it is allowed.
            if (!approval.hidden) WordButton("Approve", { actions.decide(approval.id, true, null) })
            if (!approval.hidden && more > 0 && approval.canBatch) {
                WordButton("Approve, and $more more like it", { actions.decide(approval.id, true, more) })
            }
            WordButton("Reject", { actions.decide(approval.id, false, null) }, quiet = true)
        }
    }
}

@Composable
private fun Result(result: AgentResult) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Space.md))
            .background(Tracklet.colors.card)
            .padding(Space.md),
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        when (result) {
            is AgentResult.Issues -> {
                if (result.issues.isEmpty()) Line("No issue matches", Tracklet.colors.textTertiary)
                result.issues.take(FIRST).forEach { issue ->
                    val facts = listOfNotNull(issue.state, issue.assignee, issue.project).joinToString(" · ")
                    Line("${issue.identifier}  ${issue.title}", Tracklet.colors.text)
                    if (facts.isNotEmpty()) Line(facts, Tracklet.colors.textTertiary, small = true)
                }
                if (result.total > FIRST) {
                    val shown = minOf(FIRST, result.issues.size)
                    Line("$shown of ${result.total}", Tracklet.colors.textTertiary, small = true)
                }
            }

            is AgentResult.Projects -> result.projects.forEach { project ->
                val progress = if (project.issues != null) "${project.done ?: 0} of ${project.issues}" else null
                Line(project.name, Tracklet.colors.text)
                val facts = listOfNotNull(project.status, progress).joinToString(" · ")
                if (facts.isNotEmpty()) Line(facts, Tracklet.colors.textTertiary, small = true)
            }

            is AgentResult.Names -> Line(result.names.take(NAMES).joinToString(", "), Tracklet.colors.text)
        }
    }
}

@Composable
private fun Line(text: String, color: Color, small: Boolean = false) {
    Text(
        text,
        style = if (small) Tracklet.type.caption else Tracklet.type.secondary,
        color = color,
        maxLines = 2
    )
}

/** Issues shown before the count of the rest. */
private const val FIRST = 6
private const val NAMES = 20
