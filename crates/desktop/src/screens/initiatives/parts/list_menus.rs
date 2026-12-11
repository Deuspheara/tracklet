//! The menus of the initiatives list: grouping, and the filter by status, priority and label.
//!
//! Owns: `initiative_{display,filter}_items`. State: `InitiativesUi::{group_by,
//! status_filter, priority_filter, label_filter}`.
use super::super::*;
use super::menus::check;
use crate::data::{INITIATIVE_STATUSES, initiative_status};
use crate::i18n;
use crate::screens::projects::{label_dot, menu_heading};
use std::collections::BTreeSet;

/// Add `value` to a filter set, or take it out.
fn flip<T: Ord + Copy>(set: &mut BTreeSet<T>, value: T) {
    if !set.remove(&value) {
        set.insert(value);
    }
}

impl Tracklet {
    pub(super) fn initiative_display_items(
        &mut self,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_INITIATIVES_GROUP_BY), cx));
        for (i, group) in InitGroup::ALL.into_iter().enumerate() {
            let on = self.init_ui.group_by == group;
            let row = menu_row(("init-group-opt", i), false, cx)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("init-group-opt-{i}")))
                })
                .child(div().flex_1().child(group.label()))
                .when(on, |d| d.child(check(cx)));
            let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.init_ui.group_by = group;
                this.init_ui.menu = None;
                cx.notify();
            });
            pop = pop.item(ui::NavItem::new(row, pick).choice(on).label(group.label()));
        }
        pop
    }

    /// One condition: it toggles and the popover stays.
    #[allow(clippy::too_many_arguments)]
    fn initiative_condition(
        &self,
        pop: ui::NavMenu,
        key: String,
        lead: AnyElement,
        label: String,
        on: bool,
        apply: impl Fn(&mut InitiativesUi) + 'static,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let row = menu_row(gpui::SharedString::from(key.clone()), false, cx)
            .relative()
            .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
            .child(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label.clone()),
            )
            .child(picker_checkbox(on, cx));
        let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
            apply(&mut this.init_ui);
            this.init_ui.cursor = None;
            cx.notify();
        });
        pop.item(
            ui::NavItem::new(row, pick)
                .keep_open()
                .checked(on)
                .label(label),
        )
    }

    pub(super) fn initiative_filter_items(
        &mut self,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let t = theme(cx);
        let l = self.lookup.clone();
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_INITIATIVES_STATUS), cx));
        for status in INITIATIVE_STATUSES {
            let (name, kind) = initiative_status(status);
            let on = self.init_ui.status_filter.contains(&status);
            let lead = status_icon(kind, t.status_color(kind), 14.).into_any_element();
            let key = format!("init-filter-status-{status}");
            let apply = move |u: &mut InitiativesUi| flip(&mut u.status_filter, status);
            pop = self.initiative_condition(pop, key, lead, name.into(), on, apply, cx);
        }
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_INITIATIVES_PRIORITY), cx));
        for pr in [1, 2, 3, 4, 0] {
            let on = self.init_ui.priority_filter.contains(&pr);
            let lead = priority_icon(pr, cx);
            let name = priority_name(pr).to_string();
            let key = format!("init-filter-priority-{pr}");
            let apply = move |u: &mut InitiativesUi| flip(&mut u.priority_filter, pr);
            pop = self.initiative_condition(pop, key, lead, name, on, apply, cx);
        }
        let labels = l.workspace_labels();
        if !labels.is_empty() {
            pop = pop.child(menu_heading(i18n::t(i18n::MAC_INITIATIVES_LABELS), cx));
        }
        for (i, label) in labels.into_iter().enumerate() {
            let lid = label.id;
            let on = self.init_ui.label_filter.contains(&lid);
            let lead = label_dot(label.color);
            let key = format!("init-filter-label-{i}");
            let apply = move |u: &mut InitiativesUi| flip(&mut u.label_filter, lid);
            pop = self.initiative_condition(pop, key, lead, label.name.clone(), on, apply, cx);
        }
        pop
    }
}
