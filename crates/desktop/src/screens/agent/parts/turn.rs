//! One message of the person's and everything the agent did and said in answer: the bubble, the
//! blocks in the order written, that work goes on, why it ended, and under a whole answer its
//! copy button and cost.
//!
//! Owns: `render_agent_turn`. Probes: `agent-copy-<turn>`.
//! Depends on: `answer`, `shared::agent_words`.
use super::super::answer;
use super::super::*;
use super::conversation::Counters;
use crate::i18n;
use crate::services::api_chats::{Block, Turn};
use gpui::SharedString;

/// `drawn`, with `said` for a screen reader: text painted by its parts is otherwise not read.
pub(super) fn spoken(id: SharedString, said: String, drawn: impl IntoElement) -> gpui::Div {
    div()
        .relative()
        .w_full()
        .child(
            div()
                .id(id)
                .absolute()
                .inset_0()
                .role(gpui::Role::Label)
                .aria_label(said),
        )
        .child(drawn)
}

/// Reading order leaves each turn room for its blocks, and each block for its lines.
pub(super) fn order(turn: usize, block: usize) -> u64 {
    ((turn as u64 + 1) << 24) + (block as u64) * ui::MARKDOWN_LINES
}

impl Tracklet {
    pub(super) fn render_agent_turn(
        &mut self,
        turn: &Turn,
        batch: i64,
        counters: &mut Counters,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let n = Counters::next(&mut counters.turns);
        let going = turn.going();
        let bubble = div().w_full().flex().justify_end().child(
            div()
                .max_w(gpui::relative(0.85))
                .px(px(14.))
                .py(px(9.))
                .rounded(t.radii.xl)
                .bg(t.colors.control_active)
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(t.colors.text)
                .child(ui::read_text(
                    ("agent-asked", n),
                    order(n, 0),
                    turn.prompt.clone(),
                )),
        );
        let bubble = spoken(
            format!("agent-asked-said-{n}").into(),
            i18n::fill(i18n::t(i18n::MAC_AGENT_YOU), "text", &turn.prompt),
            bubble,
        );
        let mut answered = div().w_full().flex().flex_col().gap(px(12.));
        let keys: Vec<String> = self.lookup.teams.iter().map(|x| x.key.clone()).collect();
        let stored = turn.blocks.len();
        let last = stored + turn.live.len();
        for (i, block) in turn.blocks.iter().chain(&turn.live).enumerate() {
            let key = (turn.id, i);
            // The last block of a reply being written is the one growing.
            let live = i >= stored && i + 1 == last;
            // Block 0 of the order is the prompt's.
            let at = order(n, i + 1);
            answered = answered.child(match block {
                Block::Thinking(text) => {
                    self.render_agent_thinking(key, text, live, (at, &keys), counters, cx)
                }
                Block::Text(text) => {
                    let layout = answer::shown(text, &keys);
                    let words = ui::markdown(
                        &layout,
                        SharedString::from(format!("agent-said-{n}-{i}")),
                        at,
                        ui::Voice::Answer,
                        self.agent_links(cx),
                        cx,
                    );
                    let id = format!("agent-answer-{n}-{i}").into();
                    spoken(id, layout.text.clone(), words).into_any_element()
                }
                Block::Calling(name) => self.render_agent_calling(name, cx),
                Block::Tool(step) => {
                    self.render_agent_step(key, step, (batch, going), counters, cx)
                }
            });
        }
        // Between a step and the next reply there is nothing to show but that work goes on.
        if going && turn.status != "waiting" && turn.live.is_empty() {
            answered = answered.child(
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(t.colors.text_tertiary)
                    .child(ui::spinner(14., t.colors.accent))
                    .child(i18n::t(i18n::MAC_AGENT_WORKING)),
            );
        }
        if let Some(problem) = turn.problem.as_ref().filter(|_| !going) {
            let why = agent_words::sentence(problem);
            let line = div()
                .flex()
                .items_start()
                .gap(px(8.))
                .text_color(t.colors.text_secondary)
                .child(div().h(px(20.)).flex().items_center().child(icon(
                    "triangle-alert",
                    14.,
                    t.colors.danger,
                )))
                .child(div().min_w_0().line_height(px(20.)).child(why.clone()));
            answered = answered.child(spoken(format!("agent-problem-{n}").into(), why, line));
        }
        if turn.status == "cancelled" {
            let word = agent_words::run_word(&turn.status, turn.stopped_by.as_deref());
            let word = format!("{word}.");
            let line = div().text_color(t.colors.text_tertiary).child(word.clone());
            answered = answered.child(spoken(format!("agent-ended-{n}").into(), word, line));
        }
        let words = turn.words();
        if !going && !words.is_empty() {
            let id = SharedString::from(format!("agent-copy-{n}"));
            let copy = ui::icon_btn(id.clone(), "copy", cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_AGENT_COPY_ANSWER), None)
                .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.copy_answer(words.clone(), cx)
                }));
            answered = answered.child(
                div()
                    .ml(px(-5.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(copy)
                    .when(turn.cost_micro_usd > 0, |d| {
                        d.child(agent_words::cost(turn.cost_micro_usd))
                    }),
            );
        }
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(bubble)
            .child(answered)
            .into_any_element()
    }
}
