//! Context menu actions: run a picked `CtxAct` on the target issues, clipboard copies, delete.
//!
//! Owns: `run_context_action`, `delete_confirmed_issues`.
//! Entry points: `run_context_action` (from `activate_menu_entry`), `delete_confirmed_issues`.
//! Depends on: `Tracklet::mutate` (state actions).
use super::*;
use crate::i18n;

impl Tracklet {
    /// Apply `a` to the targets of the open context menu, then close it.
    pub(crate) fn run_context_action(
        &mut self,
        a: CtxAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(MenuKind::Ctx { targets, .. }) = self.fx.menu.as_ref().map(|m| m.kind.clone())
        else {
            return;
        };
        let mut close = true;
        match a {
            CtxAct::Status(s) => self.set_field(&targets, "state_id", Value::Id(s), cx),
            CtxAct::Assign(u) => self.set_field(
                &targets,
                "assignee_id",
                u.map_or(Value::Null, Value::Id),
                cx,
            ),
            CtxAct::AssignMe => {
                let me = self.me;
                self.set_field(&targets, "assignee_id", Value::Id(me), cx)
            }
            CtxAct::Priority(p) => self.set_field(&targets, "priority", Value::Int(p), cx),
            CtxAct::Label(l) => {
                self.toggle_label(&targets, l, cx);
                close = false;
            }
            CtxAct::Project(p) => {
                self.set_field(&targets, "project_id", p.map_or(Value::Null, Value::Id), cx)
            }
            CtxAct::Cycle(c) => {
                self.set_field(&targets, "cycle_id", c.map_or(Value::Null, Value::Id), cx)
            }
            CtxAct::CopyId | CtxAct::CopyUrl | CtxAct::CopyBranch | CtxAct::CopyTitle => {
                if let Some(id) = targets.first().copied() {
                    let what = match a {
                        CtxAct::CopyId => CopyField::Id,
                        CtxAct::CopyUrl => CopyField::Url,
                        CtxAct::CopyBranch => CopyField::Branch,
                        _ => CopyField::Title,
                    };
                    self.copy_issue_field(id, what, cx);
                }
            }
            CtxAct::Open => {
                self.close_menu(window, cx);
                if let Some(id) = targets.first().copied() {
                    self.open_detail(id, window, cx);
                }
                return;
            }
            CtxAct::Archive => self.archive_issues(&targets, false, cx),
            CtxAct::Unarchive => self.archive_issues(&targets, true, cx),
            CtxAct::OpenPicker(kind) => {
                self.close_menu(window, cx);
                self.open_picker_for(kind, targets, window, cx);
                return;
            }
            CtxAct::SetParent(p) => self.set_parent(&targets, p, cx),
            CtxAct::AddSubIssue => {
                self.close_menu(window, cx);
                if let Some(id) = targets.first().copied() {
                    if self.detail.as_ref().map(|d| d.id) != Some(id) {
                        self.open_detail(id, window, cx);
                    }
                    self.open_sub_composer(window, cx);
                }
                return;
            }
            CtxAct::Duplicate => {
                if let Some(id) = targets.first().copied() {
                    self.duplicate_issue(id, cx);
                }
            }
            CtxAct::ToggleSubscribe => self.toggle_subscription(&targets, cx),
            CtxAct::Export => {
                self.close_menu(window, cx);
                let ids = self.in_list_order(targets);
                self.export_issues(ids, i18n::t(i18n::MAC_SHELL_SELECTED_ISSUES), cx);
                return;
            }
            CtxAct::ToggleFavorite => {
                if let Some(id) = targets.first().copied() {
                    self.toggle_favorite(FavKind::Issue, id, cx);
                }
            }
            CtxAct::Delete => {
                if let Some(m) = &mut self.fx.menu {
                    m.kind = MenuKind::Confirm(targets);
                }
                cx.notify();
                return;
            }
        }
        if close {
            self.close_menu(window, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn delete_confirmed_issues(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(MenuKind::Confirm(ids)) = self.fx.menu.as_ref().map(|m| m.kind.clone()) else {
            return;
        };
        self.delete_issues(&ids, cx);
        if self.detail.as_ref().is_some_and(|d| ids.contains(&d.id)) {
            self.close_menu(window, cx);
            return self.close_detail(window, cx);
        }
        self.close_menu(window, cx);
    }
}
