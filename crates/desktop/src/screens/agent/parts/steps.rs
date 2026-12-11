//! The agent's reasoning and the steps it took: one quiet line each, which opens on what is
//! behind it. Under a step: the approval it waits for, the card of what it answered, and Undo.
//!
//! Owns: `render_agent_{thinking,calling,step}`. Probes: `agent-thought-<n>`, `agent-step-<n>`,
//! `agent-undo-<n>`.
//! Depends on: `words`, `results`, `shared::{approval, agent_words}`.
use super::super::answer;
use super::super::results::card_of;
use super::super::words;
use super::super::*;
use super::conversation::Counters;
use super::turn::spoken;
use crate::i18n;
use crate::screens::shared::approval::ApprovalLook;
use crate::services::api_chats::Step;
use gpui::SharedString;

/// The tallest finished reasoning shows before it scrolls.
const THOUGHT: f32 = 280.;

/// The frame of a step's glyph, which lines up the words after it.
fn glyph(child: impl IntoElement) -> gpui::Div {
    div()
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(child)
}

impl Tracklet {
    /// A quiet line that opens on `details` and closes again.
    #[allow(clippy::too_many_arguments)]
    fn render_agent_disclosure(
        &self,
        id: SharedString,
        key: BlockKey,
        lead: gpui::Div,
        label: String,
        open: bool,
        details: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let probe = ui::probes_enabled().then(|| ui::probe(id.to_string()));
        let line = div()
            .id(id.clone())
            .pressable_toggled(label.clone(), open)
            .h(px(26.))
            .max_w_full()
            .min_w_0()
            .ml(px(-4.))
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.sm)
            .cursor_pointer()
            .text_size(t.text.body)
            .text_color(t.colors.text_tertiary)
            .hover(|d| d.text_color(t.colors.text))
            .tab_stop_ring_rounded(t.radii.sm, cx)
            .children(probe)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.agent.chosen.insert(key, !open);
                cx.notify();
            }))
            .child(lead)
            .child(div().min_w_0().truncate().child(label))
            .child(ui::disclosure_caret(
                SharedString::from(format!("{id}-caret")),
                open,
                12.,
                t.colors.text_tertiary,
            ));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(div().w_full().flex().child(line))
            .children(details.map(|details| {
                div()
                    .ml(px(7.))
                    .pl(px(16.))
                    .py(px(2.))
                    .border_l_1()
                    .border_color(t.colors.border_strong)
                    .child(details)
            }))
            .into_any_element()
    }

    /// `live`: still being written, so open unless closed.
    pub(super) fn render_agent_thinking(
        &mut self,
        key: BlockKey,
        text: &str,
        live: bool,
        (order, keys): (u64, &[String]),
        counters: &mut Counters,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let n = Counters::next(&mut counters.steps);
        let open = self.agent.chosen.get(&key).copied().unwrap_or(live);
        let details = open.then(|| {
            let layout = answer::shown(text, keys);
            let words = ui::markdown(
                &layout,
                SharedString::from(format!("agent-thinking-{n}")),
                order,
                ui::Voice::Aside,
                self.agent_links(cx),
                cx,
            );
            let id = format!("agent-thought-said-{n}").into();
            let words = spoken(id, layout.text.clone(), words);
            // While it grows the conversation follows it; afterwards it keeps to its room.
            if live {
                return words.into_any_element();
            }
            div()
                .id(("agent-thought-text", n))
                .max_h(px(THOUGHT))
                .overflow_y_scroll()
                .child(words)
                .with_scrollbar()
                .into_any_element()
        });
        let spark = icon(
            "sparkles",
            14.,
            if live {
                t.colors.accent
            } else {
                t.colors.text_tertiary
            },
        );
        let label = if live {
            i18n::t(i18n::MAC_AGENT_THINKING)
        } else {
            i18n::t(i18n::MAC_AGENT_THOUGHT)
        };
        self.render_agent_disclosure(
            format!("agent-thought-{n}").into(),
            key,
            glyph(spark),
            label.into(),
            open,
            details,
            cx,
        )
    }

    pub(super) fn render_agent_calling(&self, name: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        div()
            .h(px(26.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.body)
            .text_color(t.colors.text_tertiary)
            .child(glyph(ui::spinner(13., t.colors.text_tertiary)))
            .child(format!("{}\u{2026}", words::calling(name)))
            .into_any_element()
    }

    pub(super) fn render_agent_step(
        &mut self,
        key: BlockKey,
        step: &Step,
        (batch, going): (i64, bool),
        counters: &mut Counters,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let n = Counters::next(&mut counters.steps);
        let wrong = matches!(step.status.as_str(), "refused" | "failed");
        let busy = going && matches!(step.status.as_str(), "proposed" | "allowed");
        let lead = if busy {
            glyph(ui::spinner(13., t.colors.text_tertiary))
        } else if wrong {
            glyph(icon("triangle-alert", 14., t.colors.danger))
        } else {
            glyph(icon(
                words::icon_of(&step.name),
                14.,
                t.colors.text_tertiary,
            ))
        };
        let open = self.agent.chosen.get(&key).copied().unwrap_or(false);
        let details = open.then(|| {
            let said: Vec<String> = [
                step.summary.clone(),
                step.problem.as_deref().map(agent_words::sentence),
            ]
            .into_iter()
            .flatten()
            .collect();
            let said = match said.is_empty() {
                true => i18n::t(i18n::MAC_AGENT_NOTHING_MORE).to_string(),
                false => said.join("\n"),
            };
            let line = div()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(t.colors.text_tertiary)
                .child(said.clone());
            spoken(format!("agent-step-said-{n}").into(), said, line).into_any_element()
        });
        let line = self.render_agent_disclosure(
            format!("agent-step-{n}").into(),
            key,
            lead,
            words::step(step),
            open,
            details,
            cx,
        );
        let mut out = div().w_full().flex().flex_col().gap(px(8.)).child(line);
        if let Some(approval) = &step.approval {
            let id = approval.id;
            let look = ApprovalLook {
                index: Counters::next(&mut counters.approvals),
                most: batch,
                busy: self.agent.pending.contains(&id),
            };
            let card = self.render_approval(approval, look, cx, move |this, approve, rows, cx| {
                this.decide_in_chat(id, approve, rows, cx)
            });
            out = out.child(
                div()
                    .w_full()
                    .p(px(14.))
                    .rounded(t.radii.lg)
                    .border_1()
                    .border_color(t.colors.border_strong)
                    .bg(t.colors.raised)
                    .child(card),
            );
        }
        let card = (step.status == "done")
            .then(|| card_of(&step.result))
            .flatten();
        if let Some(card) = card {
            out = out.child(self.render_agent_card(key, &card, counters, cx));
        }
        if let Some(call) = step.call.filter(|_| step.can_undo) {
            let undo = button(
                SharedString::from(format!(
                    "agent-undo-{}",
                    Counters::next(&mut counters.undos)
                )),
                i18n::t(i18n::MAC_AGENT_UNDO),
                BtnKind::Secondary,
                self.agent.pending.contains(&call),
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.undo_in_chat(call, cx)));
            out = out.child(div().flex().child(undo));
        }
        out.into_any_element()
    }
}
