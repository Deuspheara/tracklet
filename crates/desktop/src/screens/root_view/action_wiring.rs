//! Keyboard action wiring of the root view: every `.on_action` listener, grouped by area.
//!
//! Owns: `Tracklet::wire_global_actions`, `wire_issue_actions`, `wire_navigation_actions`, `wire_screen_actions`, `wire_shell_actions`.
//! Entry points: `wire_*` (called from `root_view::render`).
//! Depends on: `app::actions`, `keymap`.
use super::*;
use crate::screens::projects::PdMenu;

use gpui::{Div, Stateful};

impl Tracklet {
    /// Dialogs close from many places that have no `Window`; when one closes while its input still
    /// holds focus, hand focus back to the list so list shortcuts work again (and typing stops
    /// reaching an input that is no longer on screen).
    pub(crate) fn release_orphan_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A picker whose comment was deleted elsewhere, or whose page was left, renders nowhere:
        // close it.
        let gone = self
            .detail
            .as_ref()
            .and_then(|d| d.reaction_picker.as_ref())
            .or(self.inbox_ui.reaction_picker.as_ref())
            .is_some_and(|p| {
                Some(p.issue) != self.reaction_issue()
                    || p.comment.is_some_and(|c| {
                        self.sync
                            .read(|core| core.pool.get(model::ModelKind::Comment, c).is_none())
                    })
            });
        if gone {
            // The button that opened it left with the comment: focus goes to the page.
            self.close_reaction_picker(window, cx);
            window.focus(&self.focus, cx);
        }
        let s = &self.settings;
        let p = &self.proj;
        let mut orphans = vec![];
        if p.dlg.is_none() {
            orphans.extend(self.init_ui.inputs().map(|i| (*i).clone()));
        }
        if s.dialog.is_none() {
            orphans.extend([&s.invite, &s.name, &s.key, &s.token_name].map(|f| f.input.clone()));
        }
        if p.dlg.is_none() {
            orphans
                .extend([&p.name, &p.summary, &p.start, &p.target, &p.note].map(|i| (*i).clone()));
        }
        if orphans.iter().any(|i| i.read(cx).is_focused(window)) {
            window.focus(&self.focus, cx);
        }
    }

    /// Palette, search, help, undo/redo, debug, theme, create and the settings shortcut.
    pub(crate) fn wire_global_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(|_: &CopySelection, window, cx| {
            if !ui::copy_selection(window, cx) {
                cx.propagate();
            }
        })
        .on_action(cx.listener(|this, _: &OpenPalette, window, cx| this.open_palette(window, cx)))
        .on_action(
            cx.listener(|this, _: &search::OpenSearch, window, cx| this.open_search(window, cx)),
        )
        .on_action(cx.listener(|this, _: &help::OpenHelp, window, cx| {
            this.open_help(HelpPage::Shortcuts, window, cx)
        }))
        .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(cx)))
        .on_action(cx.listener(|this, _: &Redo, _, cx| this.redo(cx)))
        .on_action(cx.listener(|this, _: &ToggleDebug, _, cx| {
            this.debug = !this.debug;
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
            this.run_cmd(PaletteCmd::ToggleTheme, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &CreateIssue, window, cx| this.open_create(None, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &crate::app::CreateFromTemplate, window, cx| {
                this.open_picker(PickerKind::Template, window, cx);
                if let Some(p) = &mut this.picker {
                    p.in_palette = true;
                    p.anchor = None;
                }
            }),
        )
        .on_action(cx.listener(|this, _: &settings::GoSettings, window, cx| {
            this.open_settings_page(SettingsPage::Preferences, window, cx)
        }))
    }

    /// Selection, open/close detail, pickers, archive and escape handling.
    pub(crate) fn wire_issue_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &SelectNext, _, cx| {
            team_list::KBD_NAV.store(true, std::sync::atomic::Ordering::Relaxed);
            this.move_cursor(1, cx)
        }))
        .on_action(cx.listener(|this, _: &SelectPrev, _, cx| {
            team_list::KBD_NAV.store(true, std::sync::atomic::Ordering::Relaxed);
            this.move_cursor(-1, cx)
        }))
        .on_action(cx.listener(|this, _: &ToggleSelect, _, cx| {
            if let Some(id) = this.current_id().filter(|_| !this.cursor_hidden()) {
                this.toggle_selected(id, cx);
            }
            this.move_cursor(1, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenIssue, window, cx| {
            if matches!(this.view, View::Inbox) {
                if let Some(n) = this.inbox_ui.sel {
                    let issue = this.sync.read(|c| {
                        c.pool
                            .get(ModelKind::Notification, n)
                            .and_then(|r| r.id_field("issue_id"))
                    });
                    this.mark_read(n, cx);
                    if let Some(i) = issue {
                        this.run_cmd(PaletteCmd::Open(i), window, cx);
                        this.reveal_notified(n, i, cx);
                    }
                }
            } else if matches!(this.view, View::Initiatives | View::Initiative(_)) {
                this.activate_initiative_cursor(window, cx);
            } else if let Some(key) = this.header_cursor() {
                this.toggle_group(key, cx);
            } else if let Some(id) = this.current_id().filter(|_| !this.cursor_hidden()) {
                this.open_detail(id, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &CloseDetail, window, cx| this.close_detail(window, cx)))
        .on_action(cx.listener(|this, _: &ClearSelection, window, cx| {
            if this.nav.entity_menu.is_some() {
                this.close_entity_menu(cx);
            } else if this.nav.ws_menu {
                this.close_workspace_menu(cx);
            } else if matches!(this.view, View::Settings(_))
                && (this.settings.dialog.is_some() || this.settings.menu.is_some())
            {
                this.close_settings_dialog(cx);
            } else if matches!(this.view, View::Initiatives | View::Initiative(_)) {
                this.init_ui.cursor = None;
                cx.notify();
            } else if matches!(this.view, View::Inbox) {
                if this.inbox_ui.menu.take().is_none() {
                    this.inbox_ui.sel = None;
                }
                cx.notify();
            } else if this.fx.peek.is_some() || this.fx.menu.is_some() {
                this.fx.peek = None;
                this.fx.menu = None;
                cx.notify();
            } else if !this.multi.is_empty() {
                this.multi.clear();
                this.list_ui.drop_anchor();
                cx.notify();
            } else if this.detail.is_some() {
                this.close_detail(window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &PickAssignee, window, cx| {
            this.open_picker(PickerKind::Assignee, window, cx)
        }))
        .on_action(cx.listener(|this, _: &PickStatus, window, cx| {
            this.open_picker(PickerKind::Status, window, cx)
        }))
        .on_action(cx.listener(|this, _: &PickPriority, window, cx| {
            this.open_picker(PickerKind::Priority, window, cx)
        }))
        .on_action(cx.listener(|this, _: &PickProjectPriority, _, cx| {
            if matches!(this.view, View::Project(_)) {
                this.proj.pd_menu = Some(PdMenu::Priority);
                cx.notify();
            }
        }))
        .on_action(cx.listener(|this, _: &PickLabel, window, cx| {
            this.open_picker(PickerKind::Label, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ArchiveSelected, _, cx| this.archive_targets(cx)))
    }

    /// `G` + key navigation between inbox, my issues, team, board, projects and cycles.
    pub(crate) fn wire_navigation_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(
            cx.listener(|this, _: &GoInbox, window, cx| this.set_view(View::Inbox, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &GoMyIssues, window, cx| {
                this.set_view(View::MyIssues, window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &GoTeam, window, cx| {
            if let Some(t) = this.current_team() {
                this.set_view(this.team_issues_view(t), window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &GoBoard, window, cx| {
            if let Some(t) = this.current_team() {
                this.set_view(View::Board(t), window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &GoInitiatives, window, cx| {
            this.set_view(View::Initiatives, window, cx)
        }))
        .on_action(cx.listener(|this, _: &OpenInitiativeSwitcher, window, cx| {
            this.open_switcher(GoKind::Initiative, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &GoProjects, window, cx| {
                this.set_view(View::Projects, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &GoCycles, window, cx| this.set_view(View::Cycles, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &GoViews, window, cx| this.set_view(View::Views, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &StartAgent, window, cx| this.start_agent(None, window, cx)),
        )
        .on_action(cx.listener(|this, _: &ChooseAgent, window, cx| {
            this.open_picker(PickerKind::Agent, window, cx)
        }))
        .on_action(cx.listener(|this, _: &GoTriage, window, cx| {
            if let Some(t) = this.current_team().filter(|t| this.lookup.triage_on(*t)) {
                this.set_view(View::Triage(t), window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &TriageAccept, window, cx| {
            this.begin_triage(TriageAction::Accept, window, cx)
        }))
        .on_action(cx.listener(|this, _: &TriageDecline, window, cx| {
            this.begin_triage(TriageAction::Decline, window, cx)
        }))
        .on_action(cx.listener(|this, _: &TriageDuplicate, window, cx| {
            this.begin_triage(TriageAction::Duplicate, window, cx)
        }))
        .on_action(cx.listener(|this, _: &TriageSnooze, window, cx| {
            this.begin_triage(TriageAction::Snooze, window, cx)
        }))
        .on_action(cx.listener(|this, _: &GoArchive, window, cx| {
            if let Some(t) = this.current_team() {
                this.set_view(View::Archive(t), window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &OpenProjectSwitcher, window, cx| {
            this.open_switcher(GoKind::Project, window, cx)
        }))
        .on_action(cx.listener(|this, _: &OpenCycleSwitcher, window, cx| {
            this.open_switcher(GoKind::Cycle, window, cx)
        }))
        .on_action(cx.listener(|this, _: &OpenViewSwitcher, window, cx| {
            this.open_switcher(GoKind::View, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &PrevSibling, window, cx| this.step_sibling(-1, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NextSibling, window, cx| this.step_sibling(1, window, cx)),
        )
    }

    /// Screen-local shortcuts: inbox (snooze, unread, delete) and my-issues tabs.
    pub(crate) fn wire_screen_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(
            cx.listener(|this, _: &inbox::InboxSnooze, _, cx| this.inbox_toggle_snooze_menu(cx)),
        )
        .on_action(cx.listener(|this, _: &inbox::InboxToggleUnread, _, cx| {
            this.toggle_notification_unread(cx)
        }))
        .on_action(cx.listener(|this, _: &inbox::InboxDelete, _, cx| this.delete_notification(cx)))
        .on_action(
            cx.listener(|this, _: &my_issues::MyTab1, _, cx| this.set_my_tab(MyTab::Assigned, cx)),
        )
        .on_action(
            cx.listener(|this, _: &my_issues::MyTab2, _, cx| this.set_my_tab(MyTab::Created, cx)),
        )
        .on_action(
            cx.listener(|this, _: &my_issues::MyTab3, _, cx| {
                this.set_my_tab(MyTab::Subscribed, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &my_issues::MyTab4, _, cx| this.set_my_tab(MyTab::Activity, cx)),
        )
    }

    /// History (keys and mouse buttons), sidebar, list/board, links and the workspace switcher.
    pub(crate) fn wire_shell_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        use gpui::{MouseDownEvent, NavigationDirection};
        root.on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.new_tab(window, cx)))
            .on_action(
                cx.listener(|this, _: &CloseTab, window, cx| this.close_tab(None, window, cx)),
            )
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.step_tab(1, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| this.step_tab(-1, window, cx)),
            )
            .on_action(cx.listener(|this, _: &GoForward, window, cx| this.go_forward(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(cx.listener(|this, _: &ToggleListBoard, window, cx| {
                this.toggle_list_board(window, cx)
            }))
            .on_action(cx.listener(|this, _: &CopyLink, _, cx| this.copy_link(cx)))
            .on_action(cx.listener(|this, _: &CopyGitBranch, _, cx| this.copy_git_branch(cx)))
            .on_action(
                cx.listener(|this, _: &OpenWorkspaceSwitcher, _, cx| {
                    this.toggle_workspace_menu(cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _: &MouseDownEvent, window, cx| this.go_back(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _: &MouseDownEvent, window, cx| this.go_forward(window, cx)),
            )
    }
}
