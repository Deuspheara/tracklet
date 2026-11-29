//! Capture-only states of the shell (`just capture <route> <theme> <state>`): collapsed / resizing
//! sidebar, open workspace switcher, favourites, collapsed sections, the invitation prompt.
//!
//! Owns: `nav_capture`. Called from `harness/capture/routes.rs`. Not allowed: used outside captures.
use super::*;
use crate::app::{History, team_folder_key};
use crate::screens::settings::{COLOR_CHOICES, hex_string};

impl Tracklet {
    /// Apply a shell state; false when `state` is not one of ours.
    pub(crate) fn nav_capture(&mut self, state: &str, cx: &mut Context<Self>) -> bool {
        match state {
            "invite-link" => self.prompt_invite("inv_capture".into(), cx),
            "sidebar-collapsed" => {
                self.nav.sidebar_collapsed = true;
            }
            "sidebar-resizing" => {
                self.nav.set_sidebar_w(320.);
                self.nav.resizing = true;
            }
            "sidebar-narrow" => self.nav.set_sidebar_w(200.),
            "switcher-open" => {
                let ws = self.workspace_id();
                self.nav.workspaces = vec![
                    WorkspaceInfo {
                        id: ws,
                        slug: "acme".into(),
                        name: self.lookup.workspace_name.clone(),
                    },
                    WorkspaceInfo {
                        id: Uuid::from_u128(0xa1),
                        slug: "side".into(),
                        name: "Side projects".into(),
                    },
                    WorkspaceInfo {
                        id: Uuid::from_u128(0xa2),
                        slug: "oss".into(),
                        name: "Open source".into(),
                    },
                ];
                self.nav.ws_menu = true;
            }
            "favorites" => {
                let projects: Vec<Uuid> = self.lookup.projects.iter().map(|p| p.id).collect();
                let views: Vec<Uuid> = self.lookup.views.iter().map(|v| v.0).collect();
                for p in projects.iter().take(2) {
                    self.nav.favorites.toggle(FavKind::Project, *p);
                }
                for v in views.iter().take(1) {
                    self.nav.favorites.toggle(FavKind::View, *v);
                }
                if let Some(Item::Issue(id)) = self
                    .items
                    .iter()
                    .find(|i| matches!(i, Item::Issue(_)))
                    .cloned()
                {
                    self.nav.favorites.toggle(FavKind::Issue, id);
                }
            }
            "sections-collapsed" => {
                for k in [SECTION_WORKSPACE, SECTION_VIEWS] {
                    self.nav.collapsed.insert(k.to_string());
                }
                if let Some(t) = self.lookup.teams.first() {
                    self.nav.collapsed.insert(team_folder_key(t.id));
                }
            }
            "views" | "view-menu" => {
                self.seed_capture_views(cx);
                if state == "view-menu"
                    && let Some(v) = self.lookup.views.first()
                {
                    let id = v.0;
                    self.open_entity_menu(EntityTarget::View(id), (90., 372.), cx);
                }
            }
            // A team with an icon, and a sub-team under it.
            "sub-team" => {
                let Some(parent) = self.lookup.teams.first().map(|t| t.id) else {
                    return true;
                };
                let color = hex_string(COLOR_CHOICES[4]);
                self.set_team_look(parent, "code".into(), color, cx);
                let name = &self.settings.name.input;
                name.update(cx, |i, cx| i.set_text("Icons", cx));
                self.create_team(Some(parent), model::INHERIT_ALL, cx);
                self.toasts.clear();
            }
            // A pinned tab, another one and the page showing in a third.
            "tabs" => {
                let here = self.current_route();
                let page = |view| Route { view, detail: None };
                self.nav.history = History::new(page(View::Projects));
                let h = &mut self.nav.history;
                self.nav.tabs.open(h, page(View::Initiatives));
                self.nav.tabs.open(h, here);
                self.nav.tabs.toggle_pin(0);
            }
            "back-enabled" => {
                if let Some(t) = self.lookup.teams.first().map(|t| t.id) {
                    self.nav.history.push(Route {
                        view: View::Inbox,
                        detail: None,
                    });
                    self.nav.history.push(Route {
                        view: View::Team(t),
                        detail: None,
                    });
                    self.nav.history.back();
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Three saved views (workspace, team, personal), one starred.
    fn seed_capture_views(&mut self, cx: &mut Context<Self>) {
        for (name, scope) in [
            ("Urgent issues", ViewScope::Workspace),
            ("Design backlog", ViewScope::Team),
            ("My next up", ViewScope::Personal),
        ] {
            self.apply_filter(|f, _| f.priority = Some(1), cx);
            self.save_view_as(name.into(), scope, cx);
        }
        self.filter = Filter::default();
        self.rebuild_query(cx);
        if let Some(v) = self.lookup.views.first() {
            let id = v.0;
            self.nav.favorites.toggle(FavKind::View, id);
        }
    }
}
