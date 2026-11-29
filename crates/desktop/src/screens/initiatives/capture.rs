//! Capture-only states of the initiative screens (`--route initiatives|initiative --state ...`).
//!
//! Owns: `initiative_capture`.
//! Entry points: `harness::capture::routes` calls it.
//! Not allowed: use outside the offscreen harness.
use super::state::{InitGroup, InitMenu};
use super::*;

impl Tracklet {
    /// The fixture's initiatives one under another, with priorities and a label.
    fn capture_nested_initiatives(&mut self, cx: &mut Context<Self>) {
        let rows = self.initiative_rows();
        let label = self.lookup.workspace_labels().first().map(|l| l.id);
        for (i, r) in rows.iter().enumerate() {
            self.set_initiative_priority(r.id, [2, 1, 3, 4, 0][i % 5], cx);
            self.set_initiative_status(r.id, model::INITIATIVE_ACTIVE, cx);
            if let Some(above) = i.checked_sub(1).map(|a| rows[a].id) {
                self.set_initiative_parent(r.id, Some(above), cx);
            }
        }
        if let Some((first, label)) = rows.first().zip(label) {
            self.toggle_initiative_label(first.id, label, cx);
        }
        self.toasts.clear();
    }

    /// Whether `route` is an initiative one (it is then shown in `state`).
    pub(crate) fn initiative_capture(
        &mut self,
        route: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let first = self.initiative_rows().first().map(|r| r.id);
        let state = state.unwrap_or("");
        match (route, first) {
            ("initiatives", _) => {
                if state == "empty" {
                    for r in self.initiative_rows() {
                        self.delete_initiative(r.id, cx);
                    }
                    self.toasts.clear();
                }
                if matches!(state, "nested" | "priority" | "filter" | "display") {
                    self.capture_nested_initiatives(cx);
                }
                self.set_view(View::Initiatives, window, cx);
                match state {
                    "priority" => self.init_ui.group_by = InitGroup::Priority,
                    "filter" => self.init_ui.menu = Some(InitMenu::Filter),
                    "display" => self.init_ui.menu = Some(InitMenu::Display),
                    "create" => self.open_initiative_dialog(None, window, cx),
                    "cursor" => self.move_initiative_cursor(1, cx),
                    "menu" => self.init_ui.menu = first.map(|id| InitMenu::Row(id, 520., 150.)),
                    "completed" => self.set_initiative_tab(InitTab::Completed, cx),
                    _ => {}
                }
            }
            ("initiative", Some(first)) => {
                let mut id = first;
                if matches!(
                    state,
                    "nested" | "parent-menu" | "subs-menu" | "priority-menu" | "labels-menu"
                ) {
                    self.capture_nested_initiatives(cx);
                    // One with both a parent and a child.
                    let rows = self.initiative_rows();
                    let middle = rows.iter().find(|r| {
                        r.parent.is_some() && rows.iter().any(|c| c.parent == Some(r.id))
                    });
                    id = middle.map_or(first, |r| r.id);
                }
                self.open_initiative(id, window, cx);
                match state {
                    "parent-menu" => self.init_ui.menu = Some(InitMenu::Parent(id)),
                    "subs-menu" => self.init_ui.menu = Some(InitMenu::Subs(id)),
                    "priority-menu" => self.init_ui.menu = Some(InitMenu::Priority(id)),
                    "labels-menu" => self.init_ui.menu = Some(InitMenu::Labels(id)),
                    "projects-menu" => self.init_ui.menu = Some(InitMenu::Projects(id)),
                    "status-menu" => self.init_ui.menu = Some(InitMenu::Status(id)),
                    "owner-menu" => self.init_ui.menu = Some(InitMenu::Owner(id)),
                    "more-menu" => self.init_ui.menu = Some(InitMenu::More(id)),
                    "edit" => self.open_initiative_dialog(Some(id), window, cx),
                    "update" => self.open_initiative_update_dialog(id, window, cx),
                    "cursor" => self.move_initiative_cursor(1, cx),
                    "empty" => {
                        for p in self.initiative_project_ids(id) {
                            self.set_initiative_project(id, p, false, cx);
                        }
                    }
                    "deleted" => {
                        self.delete_initiative(id, cx);
                        self.toasts.clear();
                    }
                    _ => {}
                }
            }
            // A project opened from its initiative, with the initiative menu open.
            ("initiative-project", Some(id)) => {
                self.open_initiative(id, window, cx);
                if let Some(p) = self.initiative_project_ids(id).first().copied() {
                    self.open_project(p, window, cx);
                    if state == "menu" {
                        self.proj.pd_menu = Some(crate::screens::projects::PdMenu::Initiatives);
                    }
                }
            }
            _ => return false,
        }
        true
    }
}
