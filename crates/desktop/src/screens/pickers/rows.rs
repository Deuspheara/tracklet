//! Option rows of the property picker (status, priority, assignee, label, ...).
//!
//! Owns: `Tracklet::render_picker_rows`.
//! Entry points: `picker_rows`.
//! Depends on: `app::PickerState`.
use super::*;
use crate::i18n;
use crate::screens::shared::modal::Tick;

impl Tracklet {
    /// Picker rows, and the index among them of the cursor's row.
    pub(crate) fn render_picker_rows(
        &mut self,
        palette_style: bool,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, usize) {
        let t = theme(cx);
        let Some(p) = &self.picker else {
            return (vec![], 0);
        };
        let kind = p.kind.clone();
        let sel = p.sel;
        let searching = !p.query.is_empty();
        let shown = p.shown.clone();
        let h = if palette_style { 42. } else { 32. };
        let mut rows = vec![];
        let mut cursor_row = 0;
        let mut prev_active = None::<bool>;
        for (i, o) in shown.into_iter().enumerate() {
            if matches!(kind, PickerKind::Label) && o.kind == -4 {
                if prev_active == Some(true) && !o.active {
                    rows.push(
                        div()
                            .h(px(1.))
                            .flex_none()
                            .mx(px(6.))
                            .my(px(3.))
                            .bg(t.colors.border_subtle)
                            .into_any_element(),
                    );
                }
                prev_active = Some(o.active);
            }
            if matches!(kind, PickerKind::Assignee) && i == 1 {
                rows.push(
                    div()
                        .h(px(24.))
                        .flex_none()
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_LISTS_TEAM_MEMBERS))
                        .into_any_element(),
                );
            }
            let lead: Option<AnyElement> = match (&kind, o.kind) {
                (PickerKind::Status, k) if (0..=4).contains(&k) => Some(status_icon(
                    k,
                    if k == 1 {
                        t.colors.text_tertiary
                    } else {
                        o.color.unwrap_or(t.colors.muted)
                    },
                    14.,
                )),
                (_, -2 | -3) => Some(avatar(&o.label, o.kind == -3, 16.).into_any_element()),
                (PickerKind::Assignee | PickerKind::Delegate, -1) => {
                    Some(icon("circle-user-round", 16., t.colors.text_tertiary).into_any_element())
                }
                (PickerKind::Label, -4) => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(if o.active {
                            ui::picker_checkbox(true, cx)
                        } else {
                            div().size(px(14.))
                        })
                        .child(
                            div()
                                .size(px(8.))
                                .rounded_full()
                                .bg(o.color.unwrap_or(t.colors.muted)),
                        )
                        .into_any_element(),
                ),
                (_, -4) => o
                    .color
                    .map(|c| div().size(px(9.)).rounded_full().bg(c).into_any_element()),
                (PickerKind::Parent | PickerKind::Relation(_), k) if (0..=4).contains(&k) => {
                    Some(status_icon(
                        k,
                        if k == 1 {
                            t.colors.text_tertiary
                        } else {
                            o.color.unwrap_or(t.colors.muted)
                        },
                        14.,
                    ))
                }
                (PickerKind::Parent, -1) => {
                    Some(icon("x", 14., t.colors.text_tertiary).into_any_element())
                }
                (PickerKind::Estimate, -1) => {
                    Some(icon("minus", 14., t.colors.text_tertiary).into_any_element())
                }
                (PickerKind::RelationType, -7) => Some(
                    icon(
                        RelKind::ALL[o.value.as_int().unwrap_or(0).clamp(0, 3) as usize].icon(),
                        14.,
                        t.colors.text_secondary,
                    )
                    .into_any_element(),
                ),
                (PickerKind::GoTo(go), -8) => Some(
                    icon(
                        match go {
                            GoKind::Cycle => "refresh-cw",
                            GoKind::View => "layers",
                            GoKind::Project => "box",
                            GoKind::Initiative => "target",
                        },
                        14.,
                        t.colors.text_tertiary,
                    )
                    .into_any_element(),
                ),
                (_, -5) => Some(icon("plus", 14., t.colors.text_tertiary).into_any_element()),
                (PickerKind::Priority, k) if (0..=4).contains(&k) => Some(priority_icon(k, cx)),
                _ => None,
            };
            // Numbers select only while nothing is typed: after that digits search.
            let number = number_hint(&kind, i, &o).filter(|_| !searching);
            let hint = self.render_row_hint(number, 14., cx);
            let wide_lead = matches!(kind, PickerKind::Label) && o.kind == -4;
            let lead = lead.map(|l| {
                if wide_lead {
                    div().flex_none().child(l).into_any_element()
                } else {
                    l
                }
            });
            let tick = match kind {
                PickerKind::Label if o.kind == -4 => Tick::Lead(o.active),
                PickerKind::Label => Tick::None,
                _ => Tick::End(o.active),
            };
            if i == sel && i > 0 {
                cursor_row = rows.len();
            }
            rows.push(self.render_option_row(
                i,
                h,
                i == sel,
                lead,
                o.label.clone(),
                tick,
                hint,
                cx,
                move |this, window, cx| {
                    if let Some(p) = &mut this.picker {
                        p.sel = i;
                    }
                    this.apply_picker(window, cx);
                },
            ));
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .h(px(36.))
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_LISTS_NO_RESULTS))
                    .into_any_element(),
            );
        }
        (rows, cursor_row)
    }
}
