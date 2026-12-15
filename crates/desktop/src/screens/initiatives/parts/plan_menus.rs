//! The menus for where an initiative sits: its priority, labels, parent and sub-initiatives.
//!
//! Owns: `initiative_{priority,label,parent,sub}_items`.
//! Depends on: `app/actions/initiative_plans.rs`, `menus` (`check`, menu rows).
use super::super::*;
use super::menus::check;
use crate::data::initiative_can_nest;
use crate::i18n;
use crate::screens::projects::label_dot;

impl Tracklet {
    pub(super) fn initiative_priority_items(
        &mut self,
        id: Uuid,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let now = self.initiative(id).map(|i| i.priority);
        for pr in [0, 1, 2, 3, 4] {
            let on = now == Some(pr);
            let name = priority_name(pr);
            let row = menu_row(("init-priority-opt", pr as usize), false, cx)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("init-priority-opt-{pr}")))
                })
                .child(priority_icon(pr, cx))
                .child(div().flex_1().child(name))
                .when(on, |d| d.child(check(cx)));
            let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.init_ui.menu = None;
                this.set_initiative_priority(id, pr, cx);
                cx.notify();
            });
            let key = char::from_digit(pr as u32, 10).unwrap_or('0');
            let item = ui::NavItem::new(row, set).choice(on).label(name);
            pop = pop.item(item.shortcut(key));
        }
        pop
    }

    pub(super) fn initiative_label_items(
        &mut self,
        id: Uuid,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let l = self.lookup.clone();
        let on_it = self.initiative(id).map(|i| i.labels).unwrap_or_default();
        let all = l.workspace_labels();
        if all.is_empty() {
            pop = pop.child(nothing(
                i18n::t(i18n::MAC_INITIATIVES_NO_WORKSPACE_LABELS_YET),
                cx,
            ));
        }
        for (i, label) in all.into_iter().enumerate() {
            let (lid, on) = (label.id, on_it.contains(&label.id));
            let row = menu_row(("init-label-opt", i), false, cx)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("init-label-opt-{lid}")))
                })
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
                this.toggle_initiative_label(id, lid, cx)
            });
            let item = ui::NavItem::new(row, flip).keep_open().checked(on);
            pop = pop.item(item.label(label.name.clone()));
        }
        pop
    }

    /// "No parent", then every initiative this one may go under.
    pub(super) fn initiative_parent_items(
        &mut self,
        id: Uuid,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let rows = self.initiative_rows();
        let now = rows.iter().find(|r| r.id == id).and_then(|r| r.parent);
        let choices = rows
            .iter()
            .filter(|r| now == Some(r.id) || initiative_can_nest(&rows, id, r.id))
            .map(|r| (Some(r.id), r.name.clone(), r.color));
        let none = (
            None,
            i18n::t(i18n::MAC_INITIATIVES_NO_PARENT).to_string(),
            gpui::transparent_black(),
        );
        for (i, (parent, name, color)) in std::iter::once(none).chain(choices).enumerate() {
            let on = now == parent;
            let t = theme(cx);
            let lead = match parent {
                Some(_) => self.initiative_glyph(color, 14.),
                None => icon("x", 14., t.colors.text_quaternary).into_any_element(),
            };
            let key = parent.map_or("none".to_string(), |p| p.to_string());
            let row = menu_row(("init-parent-opt", i), false, cx)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("init-parent-opt-{key}")))
                })
                .child(lead)
                .child(ellipsis(name.clone()))
                .when(on, |d| d.child(check(cx)));
            let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.init_ui.menu = None;
                this.set_initiative_parent(id, parent, cx);
                cx.notify();
            });
            pop = pop.item(ui::NavItem::new(row, set).choice(on).label(name));
        }
        pop
    }

    /// The initiatives under this one (ticked) and those that could be, then a new one.
    pub(super) fn initiative_sub_items(
        &mut self,
        id: Uuid,
        mut pop: ui::NavMenu,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let rows = self.initiative_rows();
        let choices = rows
            .iter()
            .filter(|r| r.parent == Some(id) || initiative_can_nest(&rows, r.id, id));
        for (i, r) in choices.enumerate() {
            let (child, on) = (r.id, r.parent == Some(id));
            let row = menu_row(("init-sub-opt", i), false, cx)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("init-sub-opt-{child}")))
                })
                .child(self.initiative_glyph(r.color, 14.))
                .child(ellipsis(r.name.clone()))
                .child(picker_checkbox(on, cx));
            let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                let under = this.initiative(child).is_some_and(|c| c.parent == Some(id));
                this.set_initiative_parent(child, (!under).then_some(id), cx);
            });
            let item = ui::NavItem::new(row, flip).keep_open().checked(on);
            pop = pop.item(item.label(r.name.clone()));
        }
        // Not offered under an initiative at the deepest level.
        if initiative_can_nest(&rows, Uuid::nil(), id) {
            pop = pop.item(self.initiative_menu_row(
                "init-new-sub",
                i18n::t(i18n::MAC_INITIATIVES_NEW_SUB_INITIATIVE),
                "plus",
                false,
                Box::new(move |this, window, cx| this.open_sub_initiative_dialog(id, window, cx)),
                cx,
            ));
        }
        pop
    }
}

/// A menu row's name, cut when long.
fn ellipsis(name: String) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(name)
}

/// The line of a menu with nothing to choose.
fn nothing(text: &'static str, cx: &gpui::App) -> gpui::Div {
    let t = theme(cx);
    div()
        .h(px(32.))
        .px(px(8.))
        .flex()
        .items_center()
        .text_size(t.text.small)
        .text_color(t.colors.text_tertiary)
        .child(text)
}
