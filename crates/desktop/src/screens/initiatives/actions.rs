//! Initiative screen behaviour: navigation, the keyboard cursor, menus, the create / edit and
//! update dialogs and the palette commands.
//!
//! Owns: `open_initiative`, `open_initiative_dialog`, `submit_initiative_dialog`,
//! `move_initiative_cursor`, `activate_initiative_cursor`, `delete_at_initiative_cursor`,
//! `run_initiative_cmd`.
//! Depends on: `app/actions/initiatives.rs` for every write.
use super::state::{InitDlg, InitMenu};
use super::*;
use crate::app::{InitiativeCmd, InitiativeDraft};
use crate::i18n;
use crate::screens::projects::{Dlg, PdMenu, iso_day, parse_day};
use crate::screens::settings::{COLOR_CHOICES, hex_string};
use model::Fields;
use model::{ModelKind, Value};

impl Tracklet {
    /// Navigate to the page of an initiative.
    pub(crate) fn open_initiative(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_view(View::Initiative(id), window, cx);
    }

    /// Leaving a page drops its cursor and menu.
    pub(crate) fn reset_initiative_page(&mut self) {
        self.init_ui.menu = None;
        self.init_ui.cursor = None;
        self.init_ui.scroll = gpui::ScrollHandle::new();
    }

    pub(crate) fn set_initiative_tab(&mut self, tab: InitTab, cx: &mut Context<Self>) {
        self.init_ui.tab = tab;
        self.init_ui.cursor = None;
        cx.notify();
    }

    /// What the cursor walks: initiatives on the list, projects on a page.
    fn initiative_cursor_rows(&self) -> Vec<Uuid> {
        match self.view {
            View::Initiatives => self.listed_initiatives().iter().map(|r| r.id).collect(),
            View::Initiative(id) => self.initiative_project_ids(id),
            _ => vec![],
        }
    }

    /// Up / Down (J / K): move the cursor, starting at either end.
    pub(crate) fn move_initiative_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let rows = self.initiative_cursor_rows();
        if rows.is_empty() {
            return;
        }
        let last = rows.len() as isize - 1;
        let at = self
            .init_ui
            .cursor
            .and_then(|c| rows.iter().position(|r| *r == c));
        let next = match at {
            Some(i) => (i as isize + delta).clamp(0, last),
            None if delta < 0 => last,
            None => 0,
        };
        self.init_ui.cursor = Some(rows[next as usize]);
        self.init_ui.reveal = true;
        cx.notify();
    }

    fn cursor_row(&self) -> Option<Uuid> {
        let c = self.init_ui.cursor?;
        self.initiative_cursor_rows().contains(&c).then_some(c)
    }

    /// Enter: open the row under the cursor.
    pub(crate) fn activate_initiative_cursor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.cursor_row() else { return };
        match self.view {
            View::Initiatives => self.open_initiative(id, window, cx),
            View::Initiative(_) => self.open_project(id, window, cx),
            _ => {}
        }
    }

    /// ⌘⌫: delete the initiative under the cursor (list) or take the project under the cursor
    /// out of the initiative (page). Both offer Undo.
    pub(crate) fn delete_at_initiative_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.cursor_row() else { return };
        // The cursor moves to the neighbour of the row that leaves.
        let rows = self.initiative_cursor_rows();
        let at = rows.iter().position(|r| *r == id).unwrap_or(0);
        let next = rows.get(at + 1).or_else(|| rows.get(at.wrapping_sub(1)));
        let next = next.copied();
        match self.view {
            View::Initiatives => self.delete_initiative(id, cx),
            View::Initiative(i) => self.remove_initiative_project(i, id, cx),
            _ => return,
        }
        self.init_ui.cursor = next;
    }

    /// Open `menu`, or close it when it is the one showing.
    pub(crate) fn toggle_initiative_menu(&mut self, menu: InitMenu, cx: &mut Context<Self>) {
        self.init_ui.menu = (self.init_ui.menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// The create dialog, for an initiative under `parent`.
    pub(crate) fn open_sub_initiative_dialog(
        &mut self,
        parent: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_initiative_dialog(None, window, cx);
        self.init_ui.parent = Some(parent);
    }

    /// Delete from the menu of a page: the list is where it was.
    pub(crate) fn delete_initiative_and_leave(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_initiative(id, cx);
        if self.view == View::Initiative(id) {
            self.set_view(View::Initiatives, window, cx);
        }
    }

    /// Open the create (`None`) or edit dialog.
    pub(crate) fn open_initiative_dialog(
        &mut self,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = id.and_then(|id| self.initiative(id));
        if id.is_some() && row.is_none() {
            return;
        }
        let tab_status = match (&self.view, self.init_ui.tab) {
            (View::Initiatives, InitTab::Active) => model::INITIATIVE_ACTIVE,
            (View::Initiatives, InitTab::Completed) => model::INITIATIVE_COMPLETED,
            _ => model::INITIATIVE_PLANNED,
        };
        let text = |f: fn(&InitiativeRow) -> &str| row.as_ref().map_or("", f).to_string();
        let (name, summary) = (text(|r| &r.name), text(|r| &r.summary));
        let description = text(|r| &r.description);
        let target = row
            .as_ref()
            .and_then(|r| r.target)
            .map(iso_day)
            .unwrap_or_default();
        let ui = &mut self.init_ui;
        ui.status = row.as_ref().map_or(tab_status, |r| r.status);
        ui.owner = row.as_ref().map_or(Some(self.me), |r| r.owner);
        ui.parent = None;
        ui.color = row
            .as_ref()
            .map_or_else(|| hex_string(COLOR_CHOICES[6]), |r| r.color_hex.clone());
        ui.error = None;
        ui.menu = None;
        for (input, value) in [
            (&ui.name, name),
            (&ui.summary, summary),
            (&ui.description, description),
            (&ui.target, target),
        ] {
            input.update(cx, |i, cx| i.set_text(&value, cx));
        }
        let first = ui.name.clone();
        self.proj.menu = None;
        self.proj.dlg = Some(Dlg::Initiative(InitDlg::Edit(id)));
        first.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// Open the "post an update" dialog; health starts at the last one posted.
    pub(crate) fn open_initiative_update_dialog(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last = self.initiative_updates(id).first().map(|u| u.health);
        self.init_ui.health = last.unwrap_or_else(|| health_to_i64(Health::OnTrack));
        self.init_ui.error = None;
        self.init_ui.menu = None;
        self.proj.dlg = Some(Dlg::Initiative(InitDlg::Update(id)));
        let body = self.init_ui.body.clone();
        body.update(cx, |i, cx| {
            i.set_text("", cx);
            i.focus(window, cx)
        });
        cx.notify();
    }

    /// The primary button (or Enter) of an initiative dialog.
    pub(crate) fn submit_initiative_dialog(&mut self, dlg: InitDlg, cx: &mut Context<Self>) {
        match dlg {
            InitDlg::Edit(id) => self.save_initiative_dialog(id, cx),
            InitDlg::Update(id) => {
                let body = self.init_ui.body.read(cx).text().trim().to_string();
                if body.is_empty() {
                    return;
                }
                self.proj.dlg = None;
                let health = self.init_ui.health;
                self.post_initiative_update(id, health, body, cx);
            }
        }
    }

    fn save_initiative_dialog(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let read = |i: &gpui::Entity<ui::TextInput>| i.read(cx).text().trim().to_string();
        let name = read(&self.init_ui.name);
        let summary = read(&self.init_ui.summary);
        let description = read(&self.init_ui.description);
        let target = read(&self.init_ui.target);
        let fail = |this: &mut Self, why: &str, cx: &mut Context<Self>| {
            this.init_ui.error = Some(why.into());
            cx.notify();
        };
        if name.is_empty() {
            return fail(self, i18n::t(i18n::MAC_INITIATIVES_NAME_IS_REQUIRED), cx);
        }
        let target = match target.as_str() {
            "" => None,
            s => match parse_day(s) {
                Some(d) => Some(d),
                None => return fail(self, i18n::t(i18n::MAC_INITIATIVES_DATES_FORM), cx),
            },
        };
        let draft = InitiativeDraft {
            name,
            summary,
            description,
            status: self.init_ui.status,
            owner: self.init_ui.owner,
            target,
            color: self.init_ui.color.clone(),
            parent: self.init_ui.parent,
        };
        let fields = draft_fields(&draft);
        if let Err(e) = model::validate_fields(ModelKind::Initiative, &fields, false) {
            return fail(self, &e.to_string(), cx);
        }
        self.proj.dlg = None;
        self.init_ui.menu = None;
        match id {
            Some(id) => self.save_initiative(id, draft, cx),
            // A new initiative opens: adding its projects is the next step.
            None => {
                if let Some(id) = self.create_initiative(draft, cx) {
                    self.nav.pending_view = Some(View::Initiative(id));
                }
            }
        }
        cx.notify();
    }

    /// A palette command about initiatives.
    pub(crate) fn run_initiative_cmd(
        &mut self,
        cmd: InitiativeCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use InitiativeCmd as C;
        match cmd {
            C::New => self.open_initiative_dialog(None, window, cx),
            C::Edit(id) => self.open_initiative_dialog(Some(id), window, cx),
            C::Delete(id) => self.delete_initiative_and_leave(id, window, cx),
            C::Restore(id) => self.restore_initiative(id, cx),
            C::ChangeStatus(id) => self.toggle_initiative_menu(InitMenu::Status(id), cx),
            C::SetOwner(id) => self.toggle_initiative_menu(InitMenu::Owner(id), cx),
            C::SetPriority(id) => self.toggle_initiative_menu(InitMenu::Priority(id), cx),
            C::SetLabels(id) => self.toggle_initiative_menu(InitMenu::Labels(id), cx),
            C::SetParent(id) => self.toggle_initiative_menu(InitMenu::Parent(id), cx),
            C::Subs(id) => self.toggle_initiative_menu(InitMenu::Subs(id), cx),
            C::Projects(id) => self.toggle_initiative_menu(InitMenu::Projects(id), cx),
            C::PostUpdate(id) => self.open_initiative_update_dialog(id, window, cx),
            C::OfProject(id) => {
                if self.view != View::Project(id) {
                    self.open_project(id, window, cx);
                }
                self.proj.tab = crate::screens::projects::DetailTab::Overview;
                self.proj.pd_menu = Some(PdMenu::Initiatives);
                cx.notify();
            }
        }
    }
}

/// The typed text of a draft, for validation before writing.
fn draft_fields(d: &InitiativeDraft) -> Fields {
    [
        ("name", Value::Str(d.name.clone())),
        ("summary", Value::Str(d.summary.clone())),
        ("description", Value::Str(d.description.clone())),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}
