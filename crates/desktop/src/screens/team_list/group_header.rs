//! Group header rows of the team list: caret, lead glyph, name, count and (status groups) the add
//! button. A click collapses or expands the group; dragged rows can be dropped on it.
//!
//! Owns: `render_status_header`, `render_group_header`.
//! Entry points: called from `render_list_item`.
//! Depends on: `data::{GroupKey, Item}`, `actions::toggle_group`, `row_drag`.
use super::*;
use crate::i18n;
use gpui::{SharedString, Stateful, Transformation, radians};

impl Tracklet {
    /// Status group header (caret, status icon, name, count, add button).
    pub(crate) fn render_status_header(
        &mut self,
        i: usize,
        kind: i64,
        count: usize,
        cursor: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let color = header_color(kind, &t);
        let lead = status_icon(kind, color, 14.).into_any_element();
        let add = div()
            .id(("group-add", i))
            .pressable(i18n::t(i18n::MAC_LISTS_ADD_ISSUE))
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .opacity(0.7)
            .hover(|d| d.opacity(1.))
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("list-group-add:{kind}")))
            })
            // The header under the button must not collapse.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let state = this.first_state_of_kind(kind);
                this.open_create_in_state(state, window, cx)
            }))
            .child(icon("plus", 16., t.colors.text_secondary));
        self.header_shell(i, GroupKey::Status(kind), count, cursor, lead, cx)
            .child(add)
            .into_any_element()
    }

    /// The current team's first workflow state of `kind` (the status a group's `+` creates in).
    pub(crate) fn first_state_of_kind(&self, kind: i64) -> Option<Uuid> {
        let states = self.lookup.states_by_team.get(&self.current_team()?)?;
        states
            .iter()
            .copied()
            .find(|s| self.lookup.states.get(s).is_some_and(|x| x.kind == kind))
    }

    /// Group header for any non-status grouping (assignee, priority, project, cycle, label).
    pub(crate) fn render_group_header(
        &mut self,
        i: usize,
        key: GroupKey,
        count: usize,
        cursor: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let lead: AnyElement = match key {
            GroupKey::Assignee(Some(u)) => avatar(
                &self.lookup.user_name(u),
                self.lookup.users.get(&u).is_some_and(|x| x.is_agent),
                16.,
            )
            .into_any_element(),
            GroupKey::Assignee(None) => {
                icon("circle-user-round", 16., t.colors.text_quaternary).into_any_element()
            }
            GroupKey::Priority(p) => priority_icon(p, cx),
            GroupKey::Project(_) => icon("box", 14., t.colors.text_tertiary).into_any_element(),
            GroupKey::Cycle(_) => {
                icon("refresh-cw", 14., t.colors.text_tertiary).into_any_element()
            }
            GroupKey::Label(Some(l)) => div()
                .size(px(8.))
                .rounded_full()
                .bg(self
                    .lookup
                    .labels
                    .get(&l)
                    .map_or(t.colors.muted, |x| x.color))
                .into_any_element(),
            _ => icon("tag", 14., t.colors.text_tertiary).into_any_element(),
        };
        self.header_shell(i, key, count, cursor, lead, cx)
            .into_any_element()
    }

    /// The part every header shares; the caller appends its trailing button.
    fn header_shell(
        &mut self,
        i: usize,
        key: GroupKey,
        count: usize,
        cursor: bool,
        lead: AnyElement,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let t = theme(cx);
        let status = matches!(key, GroupKey::Status(_));
        // The headings of started and finished work carry a wash of their status colour.
        let tint = match key {
            GroupKey::Status(kind @ (2 | 3)) => Some(header_color(kind, &t)),
            _ => None,
        };
        let folded = self.group_folded(key);
        let name = match key {
            GroupKey::Status(kind) => crate::data::kind_label(kind).to_string(),
            _ => key.name(&self.lookup),
        };
        let slug = key.slug();
        let caret_color = t.colors.text_quaternary.opacity(0.5);
        // Keyed by group, not by position: folding moves the headers below.
        let caret = ui::motion::tween(
            SharedString::from(format!("caret-{slug}")),
            if folded { 1. } else { 0. },
            ui::motion::FAST,
            move |v| {
                icon("caret-down-filled", 10., caret_color).with_transformation(
                    Transformation::rotate(radians(-std::f32::consts::FRAC_PI_2 * v)),
                )
            },
        );
        let drop_bg = t.colors.accent_soft;
        let drop_line = t.colors.accent;
        div()
            .id(("group", i))
            .pressable(i18n::t(i18n::MAC_LISTS_GROUP2))
            .relative()
            .h(px(metrics::GROUP_H))
            .w_full()
            .pl(px(metrics::ROW_PAD_L - 24.))
            .pr(px(15.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                ui::row_band(cx)
                    .bg(if cursor {
                        t.colors.card_hover
                    } else {
                        t.colors.group_header
                    })
                    .children(tint.map(|c| {
                        div()
                            .absolute()
                            .size_full()
                            .rounded(t.radii.md)
                            .bg(gpui::linear_gradient(
                                90.,
                                gpui::linear_color_stop(c.opacity(0.08), 0.),
                                gpui::linear_color_stop(c.opacity(0.), 0.6),
                            ))
                    }))
                    .child(ui::hover_fade(ui::HoverFade {
                        hover: t.colors.row_hover,
                        pressed: None,
                        radius: t.radii.md,
                    })),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                KBD_NAV.store(false, Ordering::Relaxed);
                window.focus(&this.focus, cx);
                this.toggle_group(key, cx)
            }))
            .can_drop(move |_, _, cx| row_drag::accepts_group(key, cx))
            .drag_over::<DragIssue>(move |s, _, _, _| {
                s.bg(drop_bg).border_1().border_color(drop_line)
            })
            .on_drop(
                cx.listener(move |this, d: &DragIssue, _, cx| this.drop_on_group(d.0, key, cx)),
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("list-group:{slug}")))
            })
            // The hover fill alone barely differs from the band: mark the keyboard cursor too.
            .when(cursor, |d| d.child(cursor_bar(t.colors.border_focus)))
            .child(div().w(px(12.)).flex_none().child(caret))
            .child(
                div()
                    .ml(px(12.))
                    .when(!status, |d| d.w(px(16.)).flex().justify_center())
                    .flex_none()
                    .child(lead),
            )
            .child(
                div()
                    .ml(px(if status { 10. } else { 9. }))
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(name),
            )
            .child(
                div()
                    .ml(px(8.))
                    .text_color(t.colors.text_tertiary)
                    .text_size(t.text.body)
                    .child(count.to_string()),
            )
            .child(div().flex_1())
    }

    /// The header of a second-level group: quieter than a group header, and not a stop of the
    /// keyboard cursor.
    pub(crate) fn render_sub_header(
        &mut self,
        i: usize,
        key: GroupKey,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .id(("list-sub", i))
            .h(px(28.))
            .w_full()
            .pl(px(metrics::ROW_PAD_L + 23.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("list-sub:{}", key.slug())))
            })
            .child(key.name(&self.lookup))
            .child(
                div()
                    .text_color(t.colors.text_tertiary)
                    .child(count.to_string()),
            )
            .into_any_element()
    }
}
