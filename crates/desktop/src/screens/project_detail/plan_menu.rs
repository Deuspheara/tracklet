//! The overview menus for a project's priority, labels and dependencies, and their chips.
//! Owns: `Tracklet::{plan_chips, plan_menu_items}`.
//! Depends on: `overview_chips::pd_menu_chip`, `app/actions/project_plans.rs`.
use super::projects::{PRow, PdMenu, label_dot};
use super::*;
use crate::i18n;
use gpui::App;

impl Tracklet {
    /// Priority, labels, "blocked by" and "blocking".
    pub(super) fn plan_chips(&mut self, p: &PRow, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let l = self.lookup.clone();
        let priority = match p.priority {
            0 => i18n::t(i18n::MAC_PROJECTS_PRIORITY).to_string(),
            n => priority_name(n).to_string(),
        };
        let labels: Vec<&LabelInfo> = p.labels.iter().filter_map(|i| l.labels.get(i)).collect();
        let (label_lead, label_text) = match labels.as_slice() {
            [] => (
                icon("tag", 14., t.colors.text_tertiary).into_any_element(),
                i18n::t(i18n::MAC_PROJECTS_LABELS).to_string(),
            ),
            [one] => (label_dot(one.color), one.name.clone()),
            many => (
                label_dot(many[0].color),
                i18n::fill(i18n::t(i18n::MAC_PROJECTS_N_LABELS), "n", many.len()),
            ),
        };
        let named = |ids: &[Uuid], verb: &str| match ids {
            [] => verb.to_string(),
            [one] => {
                let name = l.projects.iter().find(|p| p.id == *one);
                format!(
                    "{verb} {}",
                    name.map_or(i18n::t(i18n::MAC_PROJECTS_A_PROJECT), |p| p.name.as_str())
                )
            }
            many => i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_PROJECTS_VERB_PROJECTS), "verb", verb),
                "n",
                many.len(),
            ),
        };
        let blocked_color = if p.violated {
            t.colors.danger
        } else {
            t.colors.text_tertiary
        };
        let blocked = icon("triangle-alert", 14., blocked_color).into_any_element();
        let blocking = icon("arrow-right", 14., t.colors.text_tertiary).into_any_element();
        vec![
            self.pd_menu_chip(
                "pc-priority",
                priority_icon(p.priority, cx),
                priority,
                PdMenu::Priority,
                cx,
            ),
            self.pd_menu_chip("pc-labels", label_lead, label_text, PdMenu::Labels, cx),
            self.pd_menu_chip(
                "pc-blocked-by",
                blocked,
                named(&p.blockers, i18n::t(i18n::MAC_PROJECTS_BLOCKED_BY)),
                PdMenu::BlockedBy,
                cx,
            ),
            self.pd_menu_chip(
                "pc-blocking",
                blocking,
                named(&p.blocking, i18n::t(i18n::MAC_PROJECTS_BLOCKING2)),
                PdMenu::Blocking,
                cx,
            ),
        ]
    }

    pub(super) fn plan_menu_items(
        &mut self,
        menu: PdMenu,
        project: Uuid,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let t = theme(cx);
        let l = self.lookup.clone();
        let check = |cx: &App| icon("check", 12., theme(cx).colors.text_secondary);
        let nothing = |text: &'static str| {
            div()
                .h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(text)
        };
        match menu {
            PdMenu::Priority => {
                let now = l.project_plans.priority(project);
                for pr in [0, 1, 2, 3, 4] {
                    let on = now == pr;
                    let name = priority_name(pr);
                    let row = menu_row(("pd-priority", pr as usize), false, cx)
                        .child(priority_icon(pr, cx))
                        .child(div().flex_1().child(name))
                        .when(on, |d| d.child(check(cx)));
                    let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.proj.pd_menu = None;
                        this.set_project_priority(project, pr, cx)
                    });
                    let key = char::from_digit(pr as u32, 10).unwrap_or('0');
                    let item = ui::NavItem::new(row, set).choice(on).label(name);
                    pop = pop.item(item.shortcut(key));
                }
            }
            PdMenu::Labels => {
                let on_it = l.project_plans.labels(project);
                let all = l.workspace_labels();
                if all.is_empty() {
                    pop = pop.child(nothing(i18n::t(i18n::MAC_PROJECTS_NO_WORKSPACE_LABELS_YET)));
                }
                for (i, label) in all.into_iter().enumerate() {
                    let (lid, on) = (label.id, on_it.contains(&label.id));
                    let row = menu_row(("pd-label", i), false, cx)
                        .child(label_dot(label.color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(label.name.clone()),
                        )
                        .child(picker_checkbox(on, cx));
                    let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.toggle_project_label(project, lid, cx)
                    });
                    let item = ui::NavItem::new(row, flip).keep_open().checked(on);
                    pop = pop.item(item.label(label.name.clone()));
                }
            }
            PdMenu::BlockedBy | PdMenu::Blocking => {
                let blocked_by = menu == PdMenu::BlockedBy;
                let on_it = if blocked_by {
                    l.project_plans.blockers(project)
                } else {
                    l.project_plans.blocking(project)
                };
                if l.projects.iter().all(|p| p.id == project) {
                    pop = pop.child(nothing(i18n::t(i18n::MAC_PROJECTS_NO_OTHER_PROJECT)));
                }
                let others = l.projects.iter().filter(|p| p.id != project);
                for (i, other) in others.enumerate() {
                    let oid = other.id;
                    let on = on_it.contains(&oid);
                    let row = menu_row(("pd-dependency", i), false, cx)
                        .child(icon("box", 14., other.color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(other.name.clone()),
                        )
                        .child(picker_checkbox(on, cx));
                    let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        let (blocked, blocker) = if blocked_by {
                            (project, oid)
                        } else {
                            (oid, project)
                        };
                        this.toggle_project_blocker(blocked, blocker, cx)
                    });
                    let item = ui::NavItem::new(row, flip).keep_open().checked(on);
                    pop = pop.item(item.label(other.name.clone()));
                }
            }
            _ => {}
        }
        pop
    }
}
