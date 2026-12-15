//! The menus of the initiative screens, all `ui::nav_menu`s: status, owner, add / remove
//! projects, the page's `...` menu, a list row's context menu and the dialog's owner choice.
//!
//! Owns: `render_initiative_menu`, `render_initiative_form_menu`. State:
//! `InitiativesUi::menu`.
//! Depends on: `app/actions/initiatives.rs`, `actions`.
use super::super::*;
use crate::data::{INITIATIVE_STATUSES, initiative_status};
use crate::i18n;
use gpui::{App, SharedString};

pub(super) type Run = Box<dyn Fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>)>;

impl Tracklet {
    /// The open page or list menu, with its exit fade.
    pub(in super::super) fn render_initiative_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let live = self
            .init_ui
            .menu
            .filter(|m| *m != InitMenu::FormOwner)
            .map(Some);
        shared::presence::remember("initiative-menu", live.as_ref());
        if live.is_some() {
            return self.render_initiative_menu_live(cx);
        }
        if self.init_ui.menu.is_some() {
            return None;
        }
        self.render_ghost(
            "initiative-menu",
            ui::motion::EXIT_FAST,
            cx,
            |this, m: Option<InitMenu>| this.init_ui.menu = m,
            |this| this.init_ui.menu.take(),
            |this, cx| this.render_initiative_menu_live(cx),
        )
    }

    /// The owner menu of the dialog (painted above the dialog it belongs to).
    pub(in super::super) fn render_initiative_form_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        (self.init_ui.menu == Some(InitMenu::FormOwner))
            .then(|| self.render_initiative_menu_live(cx))
            .flatten()
    }

    fn render_initiative_menu_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.init_ui.menu?;
        let target: ui::Target = match menu {
            InitMenu::Row(_, x, y) => ui::Target::Point(gpui::point(px(x), px(y))),
            other => shared::popover::trigger(cx, anchor_key(other))?.into(),
        };
        let width = match menu {
            InitMenu::Projects(_) | InitMenu::Parent(_) | InitMenu::Subs(_) => 280.,
            InitMenu::Owner(_) | InitMenu::FormOwner | InitMenu::Labels(_) => 240.,
            InitMenu::Display | InitMenu::Filter => 220.,
            _ => 200.,
        };
        let name = match menu {
            InitMenu::Status(_) => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_STATUS),
            InitMenu::Owner(_) | InitMenu::FormOwner => {
                i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_OWNER)
            }
            InitMenu::Projects(_) => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_PROJECTS),
            InitMenu::Priority(_) => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_PRIORITY),
            InitMenu::Labels(_) => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_LABELS),
            InitMenu::Parent(_) => i18n::t(i18n::MAC_INITIATIVES_PARENT_INITIATIVE),
            InitMenu::Subs(_) => i18n::t(i18n::MAC_INITIATIVES_SUB_INITIATIVES),
            InitMenu::Display => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_DISPLAY),
            InitMenu::Filter => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_FILTER),
            _ => i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_ACTIONS),
        };
        let mut pop = ui::nav_menu("initiative-menu", name, target, popover_shell(width, cx));
        match menu {
            InitMenu::Status(id) => {
                let current = self.initiative(id).map(|i| i.status);
                for status in INITIATIVE_STATUSES {
                    let (name, kind) = initiative_status(status);
                    let on = current == Some(status);
                    let t = theme(cx);
                    let row = menu_row(("init-status-opt", status as usize), false, cx)
                        .relative()
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("init-status-opt-{status}")))
                        })
                        .child(status_icon(kind, t.status_color(kind), 14.))
                        .child(div().flex_1().child(name))
                        .when(on, |d| d.child(check(cx)));
                    let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.init_ui.menu = None;
                        this.set_initiative_status(id, status, cx);
                        cx.notify();
                    });
                    pop = pop.item(ui::NavItem::new(row, set).choice(on).label(name));
                }
            }
            InitMenu::Owner(_) | InitMenu::FormOwner => {
                let current = match menu {
                    InitMenu::Owner(id) => self.initiative(id).and_then(|i| i.owner),
                    _ => self.init_ui.owner,
                };
                let l = self.lookup.clone();
                let mut users: Vec<&UserInfo> = l.members().filter(|u| !u.is_agent).collect();
                users.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                let owners =
                    std::iter::once((None, i18n::t(i18n::MAC_INITIATIVES_NO_OWNER).to_string()))
                        .chain(users.into_iter().map(|u| (Some(u.id), u.name.clone())));
                for (i, (owner, name)) in owners.enumerate() {
                    let on = current == owner;
                    let t = theme(cx);
                    let lead = match owner {
                        Some(_) => avatar(&name, false, 16.).into_any_element(),
                        None => icon("circle-user-round", 16., t.colors.text_quaternary)
                            .into_any_element(),
                    };
                    let row = menu_row(("init-owner-opt", i), false, cx)
                        .relative()
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("init-owner-opt-{i}")))
                        })
                        .child(lead)
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                        .when(on, |d| d.child(check(cx)));
                    let set = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        this.init_ui.menu = None;
                        match menu {
                            InitMenu::Owner(id) => this.set_initiative_owner(id, owner, cx),
                            _ => this.init_ui.owner = owner,
                        }
                        cx.notify();
                    });
                    pop = pop.item(ui::NavItem::new(row, set).choice(on).label(name));
                }
            }
            InitMenu::Projects(id) => {
                let l = self.lookup.clone();
                let t = theme(cx);
                if l.projects.is_empty() {
                    pop = pop.child(
                        div()
                            .h(px(32.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(i18n::t(i18n::MAC_INITIATIVES_NO_PROJECTS_YET)),
                    );
                }
                for (i, p) in l.projects.iter().enumerate() {
                    let pid = p.id;
                    let on = self.initiative_has_project(id, pid);
                    let row = menu_row(("init-project-opt", i), false, cx)
                        .relative()
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("init-project-opt-{pid}")))
                        })
                        .child(ui::project_tile(p.icon, p.color.h, 14.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(p.name.clone()),
                        )
                        .child(picker_checkbox(on, cx));
                    let flip = shared::popover::dismiss_with(cx, move |this, _, cx| {
                        let on = this.initiative_has_project(id, pid);
                        this.set_initiative_project(id, pid, !on, cx);
                    });
                    pop = pop.item(
                        ui::NavItem::new(row, flip)
                            .keep_open()
                            .checked(on)
                            .label(p.name.clone()),
                    );
                }
                // Created from here, the project joins this initiative.
                pop = pop.item(self.initiative_menu_row(
                    "init-new-project",
                    i18n::t(i18n::MAC_INITIATIVES_NEW_PROJECT),
                    "plus",
                    false,
                    Box::new(|this, window, cx| this.open_project_dialog(None, window, cx)),
                    cx,
                ));
            }
            InitMenu::Priority(id) => pop = self.initiative_priority_items(id, pop, cx),
            InitMenu::Labels(id) => pop = self.initiative_label_items(id, pop, cx),
            InitMenu::Parent(id) => pop = self.initiative_parent_items(id, pop, cx),
            InitMenu::Subs(id) => pop = self.initiative_sub_items(id, pop, cx),
            InitMenu::Display => pop = self.initiative_display_items(pop, cx),
            InitMenu::Filter => pop = self.initiative_filter_items(pop, cx),
            InitMenu::More(id) | InitMenu::Row(id, ..) => {
                let items = self.initiative_actions(id, matches!(menu, InitMenu::Row(..)), cx);
                pop = pop.items(items);
            }
        }
        // Above the dialog's own layer.
        if menu == InitMenu::FormOwner {
            pop = pop.priority(40);
        }
        if matches!(menu, InitMenu::Row(..)) {
            pop = pop.gap(px(0.));
        }
        let height = if menu == InitMenu::Filter { 620. } else { 360. };
        if menu == InitMenu::Display {
            pop = pop.align(ui::Align::End);
        }
        Some(
            pop.max_height(px(height))
                .page(format!("{menu:?}"))
                .exit(shared::popover::exit_dur())
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.init_ui.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// The actions of one initiative: its page menu, or its list row's (which can also open it).
    fn initiative_actions(
        &mut self,
        id: Uuid,
        from_list: bool,
        cx: &mut Context<Self>,
    ) -> Vec<ui::NavItem> {
        let mut out = vec![];
        if from_list {
            out.push(self.initiative_menu_row(
                "init-open",
                i18n::t(i18n::MAC_INITIATIVES_OPEN_INITIATIVE),
                "target",
                false,
                Box::new(move |this, window, cx| this.open_initiative(id, window, cx)),
                cx,
            ));
        }
        out.push(self.initiative_menu_row(
            "init-edit",
            i18n::t(i18n::MAC_INITIATIVES_EDIT_INITIATIVE2),
            "pencil",
            false,
            Box::new(move |this, window, cx| this.open_initiative_dialog(Some(id), window, cx)),
            cx,
        ));
        out.push(self.initiative_menu_row(
            "init-copy-link",
            i18n::t(i18n::MAC_INITIATIVES_COPY_LINK),
            "link",
            false,
            Box::new(move |this, _, cx| this.copy_initiative_link(id, cx)),
            cx,
        ));
        if self.initiative(id).is_some_and(|i| !i.deleted) {
            out.push(self.initiative_menu_row(
                "init-delete",
                i18n::t(i18n::MAC_INITIATIVES_DELETE),
                "trash-2",
                true,
                Box::new(move |this, window, cx| this.delete_initiative_and_leave(id, window, cx)),
                cx,
            ));
        }
        out
    }

    pub(super) fn initiative_menu_row(
        &mut self,
        key: impl Into<SharedString>,
        label: &'static str,
        glyph: &'static str,
        danger: bool,
        run: Run,
        cx: &mut Context<Self>,
    ) -> ui::NavItem {
        let key: SharedString = key.into();
        let t = theme(cx);
        let tint = if danger {
            t.colors.danger
        } else {
            t.colors.text_tertiary
        };
        let row = menu_row(key.clone(), danger, cx)
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(key.to_string()))
            })
            .child(icon(glyph, 14., tint))
            .child(label);
        let act = shared::popover::dismiss_with(cx, move |this, window, cx| {
            this.init_ui.menu = None;
            run(this, window, cx);
            cx.notify();
        });
        ui::NavItem::new(row, act).label(label)
    }
}

/// Element key the menu hangs under.
fn anchor_key(menu: InitMenu) -> &'static str {
    match menu {
        InitMenu::Status(_) => "init-status",
        InitMenu::Owner(_) => "init-owner",
        InitMenu::Projects(_) => "init-add-projects",
        InitMenu::More(_) => "init-more",
        InitMenu::FormOwner => "init-form-owner",
        InitMenu::Priority(_) => "init-priority",
        InitMenu::Labels(_) => "init-labels",
        InitMenu::Parent(_) => "init-parent",
        InitMenu::Subs(_) => "init-add-subs",
        InitMenu::Display => "init-display",
        InitMenu::Filter => "init-filter",
        InitMenu::Row(..) => "",
    }
}

pub(super) fn check(cx: &App) -> gpui::Svg {
    icon("check", 12., theme(cx).colors.text_secondary)
}
