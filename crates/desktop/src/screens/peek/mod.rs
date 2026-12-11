//! Space peek: a quick-look card of the issue under the cursor. Space or Esc closes, Enter opens
//! the full issue, arrows move to the neighbouring issue.
//!
//! Owns: peek toggle, its key handler and the overlay card.
//! Entry points: `toggle_peek` (action `TogglePeek`), `render_peek_overlay` (from `filters::render_menu_overlays`).
//! Depends on: `filters::FxState::peek`, `RowData`.
use super::*;
use crate::i18n;
use gpui::KeyDownEvent;

/// How far the card slides down into place as it opens.
const PEEK_SLIDE: f32 = 12.;

impl Tracklet {
    /// Open the peek on the cursor issue, or close it when already open.
    pub(crate) fn toggle_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fx.peek.take().is_some() {
            window.focus(&self.focus, cx);
        } else if !matches!(self.view, View::Inbox | View::Settings(_) | View::Gallery) {
            self.fx.peek = self.current_id();
            if self.fx.peek.is_some() {
                window.focus(&self.fx.focus, cx);
            }
        }
        cx.notify();
    }

    /// Keys while the peek has focus.
    fn on_peek_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        match ev.keystroke.key.as_str() {
            "space" | " " | "escape" => self.toggle_peek(window, cx),
            "enter" => {
                if let Some(id) = self.fx.peek.take() {
                    self.open_detail(id, window, cx);
                }
            }
            "down" | "j" | "up" | "k" => {
                let d = if matches!(ev.keystroke.key.as_str(), "down" | "j") {
                    1
                } else {
                    -1
                };
                self.select_delta(d, cx);
                self.fx.peek = self.current_id();
                cx.notify();
            }
            _ => {}
        }
    }

    /// The peek card (backdrop + issue summary), or `None` when closed.
    pub(crate) fn render_peek_overlay(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.fx.peek.map(Some);
        shared::presence::remember("peek", live.as_ref());
        if live.is_some() {
            return self.render_peek_live(cx);
        }
        self.render_ghost(
            "peek",
            ui::motion::EXIT_BASE,
            cx,
            |this, id: Option<Uuid>| this.fx.peek = id,
            |this| this.fx.peek.take(),
            |this, cx| this.render_peek_live(cx),
        )
    }

    fn render_peek_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.fx.peek?;
        let rd = self.sync.read(|c| self.row_data(c, id))?;
        let t = theme(cx);
        let l = self.lookup.clone();
        let (desc, created_by, project, cycle) = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, id);
            let desc = match r.and_then(|r| r.get("description")) {
                Some(Value::Bytes(b)) => crate::data::shown(b).text.clone(),
                _ => String::new(),
            };
            (
                desc,
                r.and_then(|r| r.id_field("creator_id"))
                    .map(|u| l.user_name(u))
                    .unwrap_or_default(),
                r.and_then(|r| r.id_field("project_id"))
                    .and_then(|p| l.projects.iter().find(|x| x.id == p))
                    .map(|p| p.name.clone()),
                r.and_then(|r| r.id_field("cycle_id"))
                    .and_then(|p| l.cycles.iter().find(|x| x.id == p))
                    .map(|p| p.name.clone()),
            )
        });
        let state_name = self
            .sync
            .read(|c| {
                c.pool
                    .get(ModelKind::Issue, id)
                    .and_then(|r| r.id_field("state_id"))
            })
            .and_then(|s| l.states.get(&s))
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let mut chips: Vec<AnyElement> = vec![
            prop_chip(
                status_pop(("peek", id), rd.kind, rd.color, 14.),
                Some(state_name.into()),
                true,
                cx,
            )
            .into_any_element(),
            prop_chip(
                priority_pop(("peek", id), rd.priority, cx),
                Some(crate::data::priority_label(rd.priority).into()),
                rd.priority > 0,
                cx,
            )
            .into_any_element(),
            prop_chip(
                match &rd.assignee {
                    Some((n, ag)) => avatar(n, *ag, 16.).into_any_element(),
                    None => {
                        icon("circle-user-round", 16., t.colors.text_tertiary).into_any_element()
                    }
                },
                Some(
                    rd.assignee
                        .as_ref()
                        .map_or(i18n::t(i18n::MAC_LISTS_UNASSIGNED2).to_string(), |a| {
                            a.0.clone()
                        })
                        .into(),
                ),
                rd.assignee.is_some(),
                cx,
            )
            .into_any_element(),
        ];
        for (n, c) in &rd.labels {
            chips.push(
                prop_chip(
                    div().size(px(8.)).rounded_full().bg(*c).into_any_element(),
                    Some(n.clone().into()),
                    true,
                    cx,
                )
                .into_any_element(),
            );
        }
        if let Some(p) = project {
            chips.push(
                prop_chip(
                    icon("box", 14., t.colors.text_tertiary).into_any_element(),
                    Some(p.into()),
                    true,
                    cx,
                )
                .into_any_element(),
            );
        }
        if let Some(c) = cycle {
            chips.push(
                prop_chip(
                    icon("refresh-cw", 14., t.colors.text_tertiary).into_any_element(),
                    Some(c.into()),
                    true,
                    cx,
                )
                .into_any_element(),
            );
        }
        if let Some(d) = rd.due {
            chips.push(
                prop_chip(
                    icon("calendar", 14., t.colors.text_tertiary).into_any_element(),
                    Some(fmt_day(d).into()),
                    true,
                    cx,
                )
                .into_any_element(),
            );
        }
        let focus = self.fx.focus.clone();
        let panel = div()
            .w(px(560.))
            .flex()
            .flex_col()
            .rounded(t.radii.xl)
            .bg(t.colors.popover)
            .border_1()
            .border_color(t.colors.border_strong)
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(40.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(status_icon(rd.kind, rd.color, 14.))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .font_features(ui::tabular_digits())
                            .child(rd.ident.clone()),
                    )
                    .child(div().flex_1())
                    .child(shortcut_chip("Space", cx)),
            )
            .child(
                div()
                    .px(px(16.))
                    .pb(px(10.))
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(rd.title.clone()),
            )
            .child(
                div()
                    .px(px(16.))
                    .pb(px(12.))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(chips),
            )
            .child(div().h(px(1.)).bg(t.colors.border_subtle))
            .child(
                div()
                    .px(px(16.))
                    .py(px(12.))
                    .max_h(px(196.))
                    .overflow_hidden()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(if desc.is_empty() {
                        t.colors.text_quaternary
                    } else {
                        t.colors.text_secondary
                    })
                    .child(if desc.is_empty() {
                        i18n::t(i18n::MAC_LISTS_NO_DESCRIPTION).into_any_element()
                    } else {
                        ui::read_text("peek-description", 0, desc).into_any_element()
                    }),
            )
            .child(
                div()
                    .h(px(36.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(t.colors.border_subtle)
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(
                        &i18n::fill(
                            i18n::t(i18n::MAC_LISTS_CREATED_BY),
                            "day",
                            fmt_day(rd.created),
                        ),
                        "name",
                        &created_by,
                    ))
                    .child(div().flex_1())
                    .child(shortcut_chip("↵", cx))
                    .child(i18n::t(i18n::MAC_LISTS_OPEN))
                    .child(shortcut_chip("Esc", cx))
                    .child(i18n::t(i18n::MAC_LISTS_CLOSE)),
            );
        Some(
            deferred(shared::presence::exit_fade(
                div()
                    .id("fx-peek")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .key_context("FxPeek")
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.on_peek_key(ev, window, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.toggle_peek(window, cx)),
                    )
                    .flex()
                    .justify_center()
                    .pt(px(110.))
                    .child(scrim(t.colors.overlay, "fx-peek-scrim"))
                    .child(ui::enter(
                        div().child(ui::motion::swap(
                            "peek-issue",
                            id,
                            ui::motion::Enter::fade(),
                            div().child(panel),
                        )),
                        "fx-peek-panel",
                        ui::motion::BASE,
                        |el, d| el.opacity(d).mt(px(PEEK_SLIDE * (1. - d))),
                    )),
                "fx-peek-exit",
            ))
            .with_priority(15)
            .into_any_element(),
        )
    }
}
