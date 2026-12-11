//! Filter bar pieces: the value glyph, one filter chip and the bar buttons.
//!
//! Owns: `render_filter_chip`, `render_chip_lead`, `render_bar_button`.
//! Entry points: used by `filter_bar`.
//! Depends on: `super::layout` (`OP_KEYS`, `VAL_KEYS`), `super::state`.
use super::layout::{OP_KEYS, VAL_KEYS};
use super::*;
use crate::i18n;

/// Widest value text of a chip before it is cut with an ellipsis, in px.
const VALUE_MAX_W: f32 = 220.;

impl Tracklet {
    pub(crate) fn render_chip_lead(&self, c: &Clause, cx: &App) -> Option<AnyElement> {
        let t = theme(cx);
        let l = &self.lookup;
        let v = c.vals.first()?;
        Some(match (c.field, v) {
            (FilterField::Status, Val::Int(k)) => status_icon(*k, t.status_color(*k), 14.),
            (FilterField::Assignee | FilterField::Creator, Val::Me) => {
                avatar(&l.user_name(l.me), false, 16.).into_any_element()
            }
            (FilterField::Assignee | FilterField::Creator, Val::Id(u)) => avatar(
                &l.user_name(*u),
                l.users.get(u).is_some_and(|x| x.is_agent),
                16.,
            )
            .into_any_element(),
            (FilterField::Assignee, Val::Unset) => {
                icon("circle-user-round", 16., t.colors.text_tertiary).into_any_element()
            }
            (FilterField::Priority, Val::Int(p)) => priority_icon(*p, cx),
            (FilterField::Label, Val::Id(u)) => div()
                .size(px(8.))
                .rounded_full()
                .bg(l.labels.get(u).map_or(t.colors.muted, |x| x.color))
                .into_any_element(),
            (FilterField::Project, _) => {
                icon("box", 14., t.colors.text_tertiary).into_any_element()
            }
            (FilterField::Cycle, _) => {
                icon("refresh-cw", 14., t.colors.text_tertiary).into_any_element()
            }
            (FilterField::Due, _) => {
                icon("calendar", 14., t.colors.text_tertiary).into_any_element()
            }
            (FilterField::Team, _) => icon("users", 14., t.colors.text_tertiary).into_any_element(),
            (FilterField::Triage, _) => {
                icon("inbox", 14., t.colors.text_tertiary).into_any_element()
            }
            (
                f @ (FilterField::Estimate
                | FilterField::Milestone
                | FilterField::Delegate
                | FilterField::Subscriber
                | FilterField::Relation
                | FilterField::Links
                | FilterField::Created
                | FilterField::Completed),
                _,
            ) => icon(f.icon(), 14., t.colors.text_tertiary).into_any_element(),
            (FilterField::TimeInStatus, _) => {
                icon("clock", 14., t.colors.text_tertiary).into_any_element()
            }
            _ => return None,
        })
    }

    pub(crate) fn render_filter_chip(
        &mut self,
        i: usize,
        c: &Clause,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let sep = || {
            div()
                .w(px(1.))
                .h_full()
                .flex_none()
                .bg(t.colors.border_strong)
        };
        let first = c
            .vals
            .first()
            .map(|v| v.label(c.field, &l))
            .unwrap_or_default();
        let more = c.vals.len().saturating_sub(1);
        let lead = self.render_chip_lead(c, cx);
        let k = i.min(7);
        div()
            .id(("fx-chip", i))
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_strong)
            .overflow_hidden()
            .text_size(t.text.small)
            .child(
                div()
                    .h_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font_weight(FontWeight(450.))
                    .text_color(t.colors.text_secondary)
                    .child(icon(c.field.icon(), 14., t.colors.text_meta))
                    .child(c.field.name()),
            )
            .child(sep())
            .child(
                div()
                    .id(("fx-chip-op", i))
                    .pressable(c.op.label(c.field, c.vals.len()))
                    .relative()
                    .h_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_color(t.colors.text_tertiary)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .child(anchor_probe(OP_KEYS[k]))
                    .child(c.op.label(c.field, c.vals.len()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_menu(Menu::new(MenuKind::Operator(i)), window, cx)
                    })),
            )
            .child(sep())
            .child(
                div()
                    .id(("fx-chip-val", i))
                    .pressable(i18n::fill(
                        i18n::t(i18n::MAC_LISTS_FILTER_VALUE_OF),
                        "value",
                        &first,
                    ))
                    .relative()
                    .h_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font_weight(FontWeight(450.))
                    .text_color(t.colors.text)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .child(anchor_probe(VAL_KEYS[k]))
                    .children(lead)
                    .child(
                        div()
                            .max_w(px(VALUE_MAX_W))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(first),
                    )
                    .when(more > 0, |d| {
                        d.child(
                            div()
                                .text_color(t.colors.text_tertiary)
                                .child(format!("+{more}")),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        let field = this.chip_clauses().get(i).map(|c| c.field);
                        let Some(f) = field else { return };
                        let mut m = Menu::new(MenuKind::Value(i));
                        m.solo = true;
                        m.level = 1;
                        m.sub = Some(Sub::Field(f));
                        this.open_menu(m, window, cx);
                        this.open_submenu(Sub::Field(f), true, cx);
                    })),
            )
            .child(sep())
            .child(
                div()
                    .id(("fx-chip-x", i))
                    .pressable(i18n::t(i18n::MAC_LISTS_REMOVE_FILTER))
                    .h_full()
                    .w(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover_bg(t.colors.accent_soft, t.radii.pill)
                    .child(icon("x", 12., t.colors.text_tertiary))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.edit_chip(
                            i,
                            |clauses, j| {
                                if j < clauses.len() {
                                    clauses.remove(j);
                                }
                            },
                            cx,
                        )
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn render_bar_button(
        &self,
        id: &'static str,
        label: &'static str,
        bordered: bool,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(label)
            .h(px(24.))
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .cursor_pointer()
            .when(bordered, |d| {
                d.bg(t.colors.control)
                    .border_1()
                    .border_color(t.colors.border_strong)
            })
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .child(label)
    }
}
