//! Issue context menu (right click on rows and board cards) and the actions it runs; the bulk bar reuses its pages.
//!
//! Owns: `CtxAct`, opening the menu on the right targets (`open_context_menu`), per-target facts; children `items`, `actions`, `confirm`.
//! Entry points: `Tracklet::open_context_menu`, `CtxAct`.
//! Depends on: `filters` (menu state, `Entry`).
use super::filters::*;
use super::*;
use gpui::{Pixels, Point, point};

mod actions;
mod confirm;
mod items;
pub(crate) mod keys;

/// What a context-menu row does to the target issues.
#[derive(Clone)]
pub(crate) enum CtxAct {
    Status(Uuid),
    Assign(Option<Uuid>),
    AssignMe,
    Priority(i64),
    Label(Uuid),
    Project(Option<Uuid>),
    Cycle(Option<Uuid>),
    /// Save the targets as a CSV file.
    Export,
    CopyId,
    CopyUrl,
    CopyBranch,
    CopyTitle,
    Open,
    Archive,
    Unarchive,
    Delete,
    /// Close the menu and open a picker on the same targets (estimate, due date, parent, relation, team).
    OpenPicker(PickerKind),
    /// Promote to top level (`None`) or make a sub-issue of the given parent.
    SetParent(Option<Uuid>),
    /// Open the detail pane's inline sub-issue composer for the target.
    AddSubIssue,
    Duplicate,
    ToggleSubscribe,
    /// Star or unstar the (single) target issue.
    ToggleFavorite,
}

/// Facts about one target issue, for check marks.
struct Fact {
    team: Option<Uuid>,
    state: Option<Uuid>,
    assignee: Option<Uuid>,
    priority: i64,
    labels: Vec<Uuid>,
    project: Option<Uuid>,
    cycle: Option<Uuid>,
    parent: Option<Uuid>,
    archived: bool,
}

impl Tracklet {
    /// Right click on an issue: the menu acts on the multi-selection if the row is part of it,
    /// otherwise on that row alone (interactions.md 3.18).
    pub(crate) fn open_context_menu(
        &mut self,
        id: Uuid,
        pos: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        ui::claim_right_click();
        if !self.multi.contains(&id) {
            self.multi.clear();
            if let Some(ix) = self.query.ids().iter().position(|x| *x == id) {
                self.cursor = ix;
            }
        }
        let targets: Vec<Uuid> = if self.multi.is_empty() {
            vec![id]
        } else {
            self.multi.iter().copied().collect()
        };
        let mut m = Menu::new(MenuKind::Ctx {
            at: point(pos.x + px(2.), pos.y + px(2.)),
            targets,
            up: false,
        });
        let es = self.menu_entries(&m, 0, cx);
        m.sel[0] = es.iter().position(|e| !e.title).unwrap_or(0);
        self.open_menu(m, window, cx);
    }

    fn target_facts(&self, targets: &[Uuid]) -> Vec<Fact> {
        self.sync.read(|c| {
            targets
                .iter()
                .filter_map(|id| c.pool.get(ModelKind::Issue, *id))
                .map(|r| Fact {
                    team: r.id_field("team_id"),
                    state: r.id_field("state_id"),
                    assignee: r.id_field("assignee_id"),
                    priority: r.int("priority"),
                    labels: r.ids("label_ids").to_vec(),
                    project: r.id_field("project_id"),
                    cycle: r.id_field("cycle_id"),
                    parent: r.id_field("parent_id"),
                    archived: r.get("archived_at").is_some_and(|v| !v.is_null()),
                })
                .collect()
        })
    }
}
