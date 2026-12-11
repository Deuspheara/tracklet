/** The issues waiting in a team's triage queue, on a wide window: accept, decline or put off each. */
package app.tavren.tracklet.feature.issues.triage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.CapsuleChoice
import app.tavren.tracklet.designsystem.DesktopButton
import app.tavren.tracklet.designsystem.HoverRow
import app.tavren.tracklet.designsystem.LaptopRefresh
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Refreshable
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.model.Priority
import app.tavren.tracklet.model.TriageVerdict
import app.tavren.tracklet.model.WaitingIssue
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.label
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** What the triage page asks of its model. */
internal data class TriageActions(
    val choose: (String) -> Unit = {},
    val showSnoozed: (Boolean) -> Unit = {},
    val decide: (String, TriageVerdict) -> Unit = { _, _ -> },
    val refresh: () -> Unit = {}
)

@Composable
fun TriageScreen(model: TriageViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions = remember(model) { TriageActions(model::choose, model::showSnoozed, model::decide, model::refresh) }
    TriageContent(state, actions)
}

@Composable
internal fun TriageContent(state: TriageState, actions: TriageActions) {
    Screen {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader(SharedWords.navTriage, TrackletIcons.Inbox) {
                if (state.teams.size > 1) {
                    CapsuleChoice(state.teams.map { it.id to it.name }, state.team.orEmpty(), actions.choose)
                }
                LaptopRefresh(actions.refresh)
            }
            val failure = state.failure
            val queue = state.queue
            when {
                state.loading -> Notice(SharedWords.pageLoading, loading = true)

                failure != null -> Notice(failure.message()) { WordButton(SharedWords.listRetry, actions.refresh) }

                state.team == null -> Notice(SharedWords.triageNoTeam)

                queue == null || !queue.enabled -> Notice(
                    SharedWords.triageOff,
                    SharedWords.triageOffDetail
                )

                else -> Refreshable(state.loading, actions.refresh) {
                    Queue(state, queue.waiting, queue.snoozed, actions)
                }
            }
        }
    }
}

@Composable
private fun Queue(state: TriageState, waiting: List<WaitingIssue>, snoozed: Int, actions: TriageActions) {
    if (waiting.isEmpty()) {
        Notice(SharedWords.triageEmpty, if (snoozed > 0) SharedWords.triageSnoozedCount(snoozed) else null) {
            if (snoozed > 0) WordButton(SharedWords.triageShow, { actions.showSnoozed(true) })
        }
        return
    }
    val gap = if (LocalLook.current == Look.Desktop) 0.dp else Space.xs
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(gap)) {
        items(waiting, key = { it.id }) { issue ->
            Waiting(issue, busy = state.deciding == issue.id) { verdict -> actions.decide(issue.id, verdict) }
        }
        if (snoozed > 0) {
            item {
                WordButton(
                    if (state.snoozedToo) SharedWords.triageHide else SharedWords.triageShowCount(snoozed),
                    { actions.showSnoozed(!state.snoozedToo) }
                )
            }
        }
    }
}

/** The days a snooze may last, with the words for them. */
private val snoozes: List<Pair<Long, String>>
    get() = listOf(
        1L to SharedWords.triageTomorrow,
        3L to SharedWords.triageThreeDays,
        7L to SharedWords.triageWeek,
        30L to SharedWords.triageMonth
    )

private fun priorityWords(level: Int) = Priority.entries.getOrElse(level) { Priority.None }.label()

@Composable
private fun Waiting(issue: WaitingIssue, busy: Boolean, decide: (TriageVerdict) -> Unit) {
    var snoozing by remember { mutableStateOf(false) }
    if (LocalLook.current == Look.Desktop) {
        HoverRow(actions = {
            if (snoozing) {
                snoozes.forEach { (days, label) ->
                    DesktopButton({
                        snoozing = false
                        decide(TriageVerdict.Snooze(days))
                    }, label = label)
                }
            } else {
                DesktopButton({ if (!busy) decide(TriageVerdict.Accept) }, label = SharedWords.triageAccept)
                DesktopButton({ if (!busy) decide(TriageVerdict.Decline) }, label = SharedWords.triageDecline)
                DesktopButton({ if (!busy) snoozing = true }, label = SharedWords.triageSnooze)
            }
        }) {
            Text(issue.identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            Text(
                issue.title,
                Modifier.weight(1f),
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                maxLines = 1
            )
            val priority = priorityWords(issue.priority)
            Text(
                if (issue.snoozedUntil != null) SharedWords.triagePutOffWith(priority) else priority,
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        return
    }
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.screen, vertical = Space.sm)
            .semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(Space.xs)
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.md), verticalAlignment = Alignment.CenterVertically) {
            Text(issue.identifier, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
            Text(
                issue.title,
                Modifier.weight(1f),
                style = Tracklet.type.body,
                color = Tracklet.colors.text,
                maxLines = 2
            )
            Text(
                priorityWords(issue.priority),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textSecondary
            )
        }
        if (issue.snoozedUntil != null) {
            Text(SharedWords.triagePutOff, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
            WordButton(SharedWords.triageAccept, { decide(TriageVerdict.Accept) }, enabled = !busy)
            WordButton(SharedWords.triageDecline, { decide(TriageVerdict.Decline) }, enabled = !busy)
            WordButton(SharedWords.triageSnooze, { snoozing = !snoozing }, enabled = !busy, quiet = true)
        }
        if (snoozing) {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                snoozes.forEach { (days, label) ->
                    WordButton(label, {
                        snoozing = false
                        decide(TriageVerdict.Snooze(days))
                    }, enabled = !busy, quiet = true)
                }
            }
        }
    }
}
