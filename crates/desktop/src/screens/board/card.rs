//! One board card: pool lookup (`board_card_data`), its look (`card_body`, shared with the drag
//! ghost) and its behaviour (`render_card`: click, selection, drag, inline properties).
//!
//! Owns: `board_card_data`, `render_card`, `card_frame`, `card_body`, `tag_chip`.
//! Entry points: called from `column::render_column` and `ghost`.
//! Depends on: `props`, `drag`, `slot`, `shared::inline_edit`.
use super::drag::{self, card_key};
use super::ghost::CardGhost;
use super::props::{CardData, CardMarks, CardProps};
use super::*;
use crate::i18n;
use crate::screens::shared::inline_edit::{Prop, glyph_trigger, prop_trigger};
use gpui::{SharedString, WeakEntity};

fn tag_chip(label: Option<String>, lead: AnyElement, muted: bool, cx: &App) -> gpui::Div {
    let t = theme(cx);
    div()
        .h(px(24.))
        .min_w(px(24.))
        .px(px(if label.is_some() { 8. } else { 0. }))
        .flex()
        .max_w_full()
        .overflow_hidden()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .rounded_full()
        .border_1()
        .border_color(t.colors.border_panel)
        .text_size(t.text.small)
        .text_color(if muted {
            t.colors.text_quaternary
        } else {
            t.colors.text_tertiary
        })
        .child(div().flex_none().child(lead))
        .children(label.map(|l| {
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(l)
        }))
}

/// The card's box (padding, radius, border); the caller adds colours and behaviour.
pub(super) fn card_frame(cx: &App) -> gpui::Div {
    let t = theme(cx);
    div()
        .relative()
        .w_full()
        .flex_none()
        .px(px(12.))
        .pt(px(12.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .rounded(t.radii.md)
        .border_1()
}

/// The frame's border, top and bottom: a measured card is its padding box, this much short.
const BORDERS: f32 = 2.;

/// What a card shows. With `app` its properties open their pickers; without (the drag ghost)
/// it is only a picture.
pub(super) fn card_body(
    d: &CardData,
    props: CardProps,
    app: Option<&WeakEntity<Tracklet>>,
    cx: &App,
) -> Vec<AnyElement> {
    let t = theme(cx);
    let rd = &d.rd;
    let id = rd.id;
    // Glyphs pop when their value changes; the drag ghost has its own memory.
    let pop_slot = (if app.is_some() { "card" } else { "ghost" }, id);
    let tertiary = t.colors.text_tertiary;
    // A chip that edits `prop`; `n` tells apart several chips of the same property.
    let edit = |prop: Prop, n: usize, chip: gpui::Div| -> AnyElement {
        let Some(app) = app else {
            return chip.into_any_element();
        };
        let surface = format!("card{n}");
        div()
            .id((prop.name(), n))
            .flex()
            .min_w_0()
            .max_w_full()
            .child(
                prop_trigger(app, &surface, prop, id, t.radii.md, cx)
                    .flex()
                    .min_w_0()
                    .max_w_full()
                    .child(chip),
            )
            .into_any_element()
    };
    let glyph = |prop: Prop, size: f32, el: AnyElement| -> AnyElement {
        match app {
            Some(app) => glyph_trigger(app, "card0", prop, id, size, el, cx).into_any_element(),
            None => el,
        }
    };

    let mut chips: Vec<AnyElement> = vec![];
    if props.due
        && let Some(due) = rd.due
    {
        let today = today();
        let overdue = due <= today && rd.kind < STATE_DONE;
        let label = if due == today {
            i18n::t(i18n::MAC_LISTS_TODAY).to_string()
        } else {
            fmt_day(due)
        };
        let color = if overdue { t.colors.danger } else { tertiary };
        let lead = icon("calendar", 14., color).into_any_element();
        chips.push(edit(Prop::Due, 0, tag_chip(Some(label), lead, false, cx)));
    }
    if let Some(e) = &rd.estimate {
        let lead = icon("target", 12., tertiary).into_any_element();
        chips.push(edit(
            Prop::Estimate,
            0,
            tag_chip(Some(e.clone()), lead, false, cx),
        ));
    }
    if rd.blocked {
        let lead = icon("relation-blocks", 14., t.colors.warn).into_any_element();
        chips.push(tag_chip(None, lead, false, cx).into_any_element());
    }
    if props.sub_issues
        && let Some((done, total)) = d.sub
    {
        let lead = icon("circle-dot", 14., t.colors.accent).into_any_element();
        let label = Some(format!("{done}/{total}"));
        chips.push(tag_chip(label, lead, false, cx).into_any_element());
    }
    if props.time_in_status {
        let lead = icon("clock", 12., tertiary).into_any_element();
        let held = duration_text(display_now_ms() - rd.state_since);
        chips.push(tag_chip(Some(held), lead, false, cx).into_any_element());
    }
    if props.updated {
        let lead = icon("pencil", 12., tertiary).into_any_element();
        let day = Some(fmt_day(rd.updated));
        chips.push(tag_chip(day, lead, false, cx).into_any_element());
    }
    if props.priority {
        let glyph = priority_pop(pop_slot, rd.priority, cx);
        let chip = tag_chip(None, glyph, false, cx);
        chips.push(edit(Prop::Priority, 0, chip));
    }
    if props.project
        && let Some((name, color, glyph)) = &d.project
    {
        let lead = ui::project_tile(glyph, color.h, 14.).into_any_element();
        let chip = tag_chip(Some(name.clone()), lead, false, cx);
        chips.push(edit(Prop::Project, 0, chip));
    }
    if props.labels {
        for (n, (name, color)) in d.labels.iter().enumerate() {
            let dot = div()
                .size(px(8.))
                .rounded_full()
                .bg(*color)
                .into_any_element();
            let chip = tag_chip(Some(name.clone()), dot, false, cx);
            chips.push(edit(Prop::Labels, n, chip));
        }
    }

    let has_assignee_slot = props.assignee;
    let mut out: Vec<AnyElement> = vec![
        div()
            .h(px(16.))
            .flex()
            .items_center()
            .gap(px(6.))
            .pr(px(if has_assignee_slot { 22. } else { 0. }))
            .when(props.id, |r| {
                r.child(
                    div()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .font_features(ui::tabular_digits())
                        .child(rd.ident.clone()),
                )
            })
            .when_some(d.parent.clone(), |r, (pid, ptitle)| {
                r.child(icon("chevron-right", 12., tertiary)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.small)
                        .text_color(tertiary)
                        .child(if props.id { ptitle } else { pid }),
                )
            })
            .into_any_element(),
        div()
            .mt(px(4.))
            .flex()
            .items_start()
            .gap(px(8.))
            .pr(px(if has_assignee_slot { 22. } else { 0. }))
            .when(props.status, |r| {
                let status = status_pop(pop_slot, rd.kind, rd.color, 14.);
                r.child(div().h(px(18.)).flex().items_center().child(glyph(
                    Prop::Status,
                    14.,
                    status,
                )))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_h(px(36.))
                    .overflow_hidden()
                    .line_height(px(18.))
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(rd.title.clone()),
            )
            .into_any_element(),
    ];
    if !chips.is_empty() {
        out.push(
            div()
                .mt(px(6.))
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(chips)
                .into_any_element(),
        );
    }
    if has_assignee_slot {
        let who = match &rd.assignee {
            Some((n, ag)) => avatar(n, *ag, 16.).into_any_element(),
            None => icon("circle-user-round", 16., t.colors.text_quaternary).into_any_element(),
        };
        out.push(
            div()
                .absolute()
                .top(px(13.))
                .right(px(12.))
                .child(glyph(Prop::Assignee, 16., who))
                .into_any_element(),
        );
    }
    out
}

impl Tracklet {
    /// Forget the measured heights when cards start to look different altogether.
    pub(super) fn check_card_look(&mut self, props: CardProps, cx: &App) {
        let look = Some((props, theme(cx).text.body));
        if self.board_ui.measured_as != look {
            self.board_ui.measured_as = look;
            self.board_ui.remeasure_all();
        }
    }

    /// Height of the card of `issue` as last laid out; `None` if it has to be drawn to know.
    pub(super) fn card_height(&self, issue: Uuid, cx: &App) -> Option<f32> {
        self.board_ui
            .measured
            .contains(&issue)
            .then(|| ui::bounds_of(cx, &card_key(issue)))
            .flatten()
            .map(|b| f32::from(b.size.height))
            .filter(|h| *h > 0.)
            .map(|h| h + BORDERS)
    }

    /// Gather everything a card shows from the pool.
    pub(crate) fn board_card_data(
        &self,
        c: &sync_client::ClientCore,
        id: Uuid,
    ) -> Option<CardData> {
        let rd = self.row_data(c, id)?;
        let r = c.pool.get(ModelKind::Issue, id)?;
        let l = &self.lookup;
        let parent = r.id_field("parent_id").and_then(|p| {
            c.pool
                .get(ModelKind::Issue, p)
                .map(|pr| (l.identifier(pr), pr.str("title").to_string()))
        });
        let project = r
            .id_field("project_id")
            .and_then(|p| l.projects.iter().find(|x| x.id == p))
            .map(|p| (p.name.clone(), p.color, p.icon));
        let labels = r
            .ids("label_ids")
            .iter()
            .filter_map(|x| l.labels.get(x))
            .map(|x| (x.name.clone(), x.color))
            .collect();
        let (mut total, mut done) = (0, 0);
        let subs = c.pool.by_index(ModelKind::Issue, "parent_id", id);
        for s in subs.filter(|s| !is_trashed(&c.pool, s.id)) {
            total += 1;
            let kind = s
                .id_field("state_id")
                .and_then(|x| l.states.get(&x))
                .map_or(1, |x| x.kind);
            if kind >= 3 {
                done += 1;
            }
        }
        Some(CardData {
            rd,
            parent,
            project,
            labels,
            sub: (total > 0).then_some((done, total)),
            state: r.id_field("state_id").unwrap_or_default(),
        })
    }

    /// Render one card (`marks`: keyboard cursor, drag origin).
    pub(crate) fn render_card(
        &self,
        d: CardData,
        props: CardProps,
        marks: CardMarks,
        probe: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = d.rd.id;
        let selected = self.multi.contains(&id);
        let title = d.rd.title.clone();
        let group = SharedString::from(format!("card-{id}"));
        let app = cx.weak_entity();
        let body = card_body(&d, props, Some(&app), cx);
        let origin = marks.origin;
        let drag_data = d.clone();
        let card = card_frame(cx)
            .id(("card", id.as_u128() as usize))
            .pressable_selected(format!("{} {title}", d.rd.ident), selected)
            .when(marks.cursor, |d| d.aria_active_descendant())
            .group(group)
            .when(ui::probes_enabled(), |d| d.child(ui::probe(probe.clone())))
            .child(ui::trigger_bounds(card_key(id)))
            .bg(if selected {
                t.colors.row_selected
            } else if marks.cursor {
                t.colors.row_hover
            } else {
                t.colors.raised
            })
            .border_color(if selected {
                t.colors.accent.opacity(0.4)
            } else if marks.cursor {
                t.colors.border_strong
            } else {
                t.colors.border_subtle.opacity(0.6)
            })
            .shadow_xs()
            .cursor_pointer()
            .hover(|d| d.border_color(t.colors.border_strong))
            // The pointer takes over: its hover is the only highlight from now on.
            .on_mouse_move(cx.listener(move |this, _: &gpui::MouseMoveEvent, _, cx| {
                if this.board_ui.kbd_cursor && !cx.has_active_drag() {
                    this.board_ui.kbd_cursor = false;
                    if let Some(ix) = this.query.ids().iter().position(|x| *x == id) {
                        this.cursor = ix;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.open_context_menu(id, ev.position, window, cx)
                }),
            )
            .active(|d| d.opacity(0.96))
            .when(origin.is_some(), |c| {
                c.on_drag(DragIssue(id, title), move |_, _, window, cx| {
                    drag::start(id, origin, window.mouse_position(), cx);
                    let data = drag_data.clone();
                    cx.new(|_| CardGhost { data, props })
                })
            })
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                if let Some(ix) = this.query.ids().iter().position(|x| *x == id) {
                    this.cursor = ix;
                }
                window.focus(&this.focus, cx);
                if !this.click_select(id, ev.modifiers(), cx) {
                    this.open_detail(id, window, cx);
                }
            }))
            .children(body)
            .children(shared::row_flash::row_flash(
                id,
                t.radii.lg,
                t.colors.raised,
                Some(t.colors.accent_soft),
            ))
            .into_any_element();
        match self.board_ui.settle.filter(|s| s.issue == id) {
            Some(s) => slot::settling(card, s),
            None => card,
        }
    }
}
