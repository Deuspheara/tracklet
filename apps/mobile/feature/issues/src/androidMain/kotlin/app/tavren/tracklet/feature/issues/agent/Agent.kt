/** The Agent on a wide window: the chats on the left, the conversation beside them. */
package app.tavren.tracklet.feature.issues.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tavren.tracklet.designsystem.LocalLook
import app.tavren.tracklet.designsystem.Look
import app.tavren.tracklet.designsystem.Notice
import app.tavren.tracklet.designsystem.Screen
import app.tavren.tracklet.designsystem.ScreenAction
import app.tavren.tracklet.designsystem.ScreenActions
import app.tavren.tracklet.designsystem.ScreenHeader
import app.tavren.tracklet.designsystem.Space
import app.tavren.tracklet.designsystem.Tracklet
import app.tavren.tracklet.designsystem.WordButton
import app.tavren.tracklet.designsystem.generated.TrackletIcons
import app.tavren.tracklet.designsystem.readingColumn
import app.tavren.tracklet.model.AgentBlock
import app.tavren.tracklet.model.AgentChatSummary
import app.tavren.tracklet.model.AgentTurn
import app.tavren.tracklet.presentation.SharedWords
import app.tavren.tracklet.presentation.message
import org.koin.compose.viewmodel.koinViewModel

/** What the agent's screen asks of its model. */
internal data class AgentActions(
    val open: (String?) -> Unit = {},
    val send: (String) -> Unit = {},
    val stop: () -> Unit = {},
    val decide: (String, Boolean, Int?) -> Unit = { _, _, _ -> },
    val undo: (String) -> Unit = {},
    val refresh: () -> Unit = {}
)

/** Chats with the agent. */
@Composable
fun AgentScreen(model: AgentViewModel = koinViewModel()) {
    val state by model.state.collectAsStateWithLifecycle()
    val actions =
        remember(model) {
            AgentActions(model::open, model::send, model::stop, model::decide, model::undo, model::refresh)
        }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.shown() }
    AgentContent(state, actions)
}

@Composable
internal fun AgentContent(state: AgentState, actions: AgentActions) {
    Screen {
        Row(Modifier.fillMaxSize()) {
            Chats(state, actions)
            Column(Modifier.weight(1f).fillMaxHeight()) {
                ScreenHeader(SharedWords.navAgent, TrackletIcons.Agent) {
                    ScreenActions(
                        primary = ScreenAction(SharedWords.agentNewChat, {
                            actions.open(null)
                        }, TrackletIcons.Plus)
                    )
                }
                val failure = state.failure
                when {
                    state.loading -> Notice(SharedWords.pageLoading, loading = true)

                    failure != null && state.chats.isEmpty() -> Notice(failure.message()) {
                        WordButton(SharedWords.listRetry, actions.refresh)
                    }

                    else -> Conversation(state, actions)
                }
            }
        }
    }
}

@Composable
private fun Chats(state: AgentState, actions: AgentActions) {
    Column(Modifier.width(CHATS_WIDTH).fillMaxHeight().background(Tracklet.colors.card)) {
        Text(
            SharedWords.agentChats,
            Modifier.padding(Space.lg).semantics { heading() },
            style = Tracklet.type.bodyStrong,
            color = Tracklet.colors.text
        )
        if (state.chats.isEmpty()) {
            Text(
                SharedWords.agentNoChats,
                Modifier.padding(horizontal = Space.lg),
                style = Tracklet.type.caption,
                color = Tracklet.colors.textTertiary
            )
        }
        LazyColumn(Modifier.fillMaxSize()) {
            items(state.chats, key = {
                it.id
            }) { chat -> ChatRow(chat, chat.id == state.open) { actions.open(chat.id) } }
        }
    }
}

@Composable
private fun ChatRow(chat: AgentChatSummary, chosen: Boolean, onClick: () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(if (chosen) Tracklet.colors.controlActive else Tracklet.colors.card)
            .clickable(onClick = onClick)
            .padding(horizontal = Space.lg, vertical = Space.sm)
            .semantics(mergeDescendants = true) {}
    ) {
        Text(chat.title, style = Tracklet.type.secondary, color = Tracklet.colors.text, maxLines = 2)
        if (chat.going) Text(SharedWords.agentWorking, style = Tracklet.type.caption, color = Tracklet.colors.accent)
    }
}

@Composable
private fun Conversation(state: AgentState, actions: AgentActions) {
    val scroll = rememberScrollState()
    val size = state.turns.sumOf { it.blocks.size + it.live.size + 1 }
    LaunchedEffect(state.open, size) { scroll.animateScrollTo(scroll.maxValue) }
    Column(Modifier.fillMaxSize()) {
        // A laptop's new chat says what to do in the middle of the page.
        if (state.turns.isEmpty() && LocalLook.current == Look.Desktop) {
            Notice(
                SharedWords.agentAsk,
                SharedWords.agentAskHint,
                Modifier.weight(1f).fillMaxWidth(),
                glyph = TrackletIcons.Agent
            )
        } else {
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(scroll)
                    .readingColumn()
                    .padding(horizontal = Space.screen, vertical = Space.md),
                verticalArrangement = Arrangement.spacedBy(Space.lg)
            ) {
                if (state.turns.isEmpty()) {
                    Text(
                        SharedWords.agentAskLine,
                        style = Tracklet.type.secondary,
                        color = Tracklet.colors.textSecondary
                    )
                }
                state.turns.forEach { turn -> Turn(turn, state.batch, actions) }
            }
        }
        val unavailable = state.unavailable
        if (unavailable != null) {
            Text(
                unavailable,
                Modifier.fillMaxWidth().readingColumn().padding(Space.screen),
                style = Tracklet.type.secondary,
                color = Tracklet.colors.textSecondary
            )
        } else {
            Composer(state, actions)
        }
    }
}

@Composable
private fun Turn(turn: AgentTurn, batch: Int, actions: AgentActions) {
    Column(Modifier.widthIn(max = MEASURE), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        Text(
            turn.prompt,
            Modifier
                .clip(RoundedCornerShape(Space.md))
                .background(Tracklet.colors.controlActive)
                .padding(Space.md),
            style = Tracklet.type.body,
            color = Tracklet.colors.text
        )
        (turn.blocks + turn.live).forEach { block -> Block(block, batch, actions) }
        if (turn.going && turn.live.isEmpty()) {
            Text(SharedWords.agentWorking, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
        turn.problem?.let { Text(it, style = Tracklet.type.caption, color = Tracklet.colors.danger) }
        if (turn.stoppedBy !=
            null
        ) {
            Text(SharedWords.agentStopped, style = Tracklet.type.caption, color = Tracklet.colors.textTertiary)
        }
    }
}

@Composable
private fun Block(block: AgentBlock, batch: Int, actions: AgentActions) {
    when (block) {
        is AgentBlock.Text -> Text(block.text, style = Tracklet.type.body, color = Tracklet.colors.text)

        is AgentBlock.Thinking -> Text(
            block.text,
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary,
            maxLines = 3
        )

        is AgentBlock.Calling -> Text(
            SharedWords.agentUsing(block.name.words()),
            style = Tracklet.type.caption,
            color = Tracklet.colors.textTertiary
        )

        is AgentBlock.Tool -> Step(block, batch, actions)
    }
}

@Composable
private fun Composer(state: AgentState, actions: AgentActions) {
    var draft by remember(state.open) { mutableStateOf("") }
    Row(
        Modifier.fillMaxWidth().readingColumn().padding(Space.screen),
        horizontalArrangement = Arrangement.spacedBy(Space.md),
        verticalAlignment = Alignment.Bottom
    ) {
        state.credits?.let { CreditsPill(it) }
        Box(
            Modifier
                .weight(1f)
                .clip(RoundedCornerShape(Space.md))
                .border(1.dp, Tracklet.colors.borderSubtle, RoundedCornerShape(Space.md))
                .padding(Space.md)
        ) {
            BasicTextField(
                draft,
                { draft = it },
                Modifier.fillMaxWidth(),
                textStyle = Tracklet.type.body.copy(color = Tracklet.colors.text),
                cursorBrush = SolidColor(Tracklet.colors.accent),
                decorationBox = { field ->
                    if (draft.isEmpty()) {
                        Text(
                            SharedWords.agentPlaceholder,
                            style = Tracklet.type.body,
                            color = Tracklet.colors.textTertiary
                        )
                    }
                    field()
                }
            )
        }
        if (state.going) {
            WordButton(SharedWords.agentStop, actions.stop)
        } else {
            WordButton(SharedWords.agentSend, {
                actions.send(draft)
                draft = ""
            }, enabled = draft.isNotBlank() && !state.sending)
        }
    }
}

/** What is left to spend on the agent. */
@Composable
private fun CreditsPill(left: Long) {
    val said = SharedWords.agentCredits(left.toInt())
    Row(
        Modifier
            // As tall as the line beside it, so that the two read as one.
            .heightIn(min = 44.dp)
            .clip(CircleShape)
            .border(1.dp, Tracklet.colors.borderSubtle, CircleShape)
            .padding(horizontal = Space.md)
            .clearAndSetSemantics { contentDescription = said },
        horizontalArrangement = Arrangement.spacedBy(Space.xs),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(TrackletIcons.Sparkles, null, Modifier.size(14.dp), tint = Tracklet.colors.accent)
        Text("$left", style = Tracklet.type.secondary, color = Tracklet.colors.textSecondary, maxLines = 1)
    }
}

private val CHATS_WIDTH = 260.dp
private val MEASURE = 720.dp
