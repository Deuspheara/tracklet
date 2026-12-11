//! A team's default display options: its list and board open with them for whoever has not
//! chosen their own; each person's choice is remembered per team on this computer.
//! Owns: `Tracklet::{open_team_display, close_team_display, team_default, set_team_default,
//! can_set_team_default}`. Entry points: view changes (`navigation`), the display popover.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::{DisplayOpts, View};
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// The team whose default the page on screen follows (its list or board).
    pub(crate) fn display_team(&self) -> Option<Uuid> {
        match self.view {
            View::Team(t) | View::Board(t) => Some(t),
            _ => None,
        }
    }

    pub(crate) fn team_default(&self, team: Uuid) -> Option<DisplayOpts> {
        self.lookup.team_displays.get(&team).copied()
    }

    /// On arriving at a team with a default: show it, or this person's own choice for the team.
    pub(in crate::app) fn open_team_display(&mut self) {
        let Some(team) = self.display_team() else {
            return;
        };
        let Some(default) = self.team_default(team) else {
            return;
        };
        self.ensure_list_prefs();
        let own = self
            .list_ui
            .prefs
            .displays
            .get(&team.to_string())
            .and_then(|json| serde_json::from_str(json).ok());
        let outer = self.fx.display;
        self.fx.display = own.unwrap_or(default);
        self.fx.team_display = Some((team, outer));
    }

    /// On leaving: remember a choice that differs from the default, and give the other lists
    /// their options back.
    pub(in crate::app) fn close_team_display(&mut self) {
        let Some((team, outer)) = self.fx.team_display.take() else {
            return;
        };
        let key = team.to_string();
        let own = (Some(self.fx.display) != self.team_default(team))
            .then(|| serde_json::to_string(&self.fx.display).ok())
            .flatten();
        match own {
            Some(json) => self.list_ui.prefs.displays.insert(key, json),
            None => self.list_ui.prefs.displays.remove(&key),
        };
        self.save_list_prefs();
        self.fx.display = outer;
    }

    pub(crate) fn can_set_team_default(&self) -> bool {
        self.display_team().is_some() && self.settings_my_role() >= ROLE_ADMIN
    }

    /// Make what this page shows the team's default for everyone.
    pub(crate) fn set_team_default(&mut self, cx: &mut Context<Self>) {
        if !self.can_set_team_default() {
            return;
        }
        let Some(team) = self.display_team() else {
            return;
        };
        let shown = DisplayOpts {
            board: false,
            ..self.fx.display
        };
        let Ok(display) = serde_json::to_string(&shown) else {
            return;
        };
        let id = team_display_id(team);
        let exists = self
            .sync
            .read(|c| c.pool.get(ModelKind::TeamDisplay, id).is_some());
        let op = if exists {
            Op::Update {
                model: ModelKind::TeamDisplay,
                id,
                fields: Fields::from([("display".to_string(), Value::Str(display))]),
            }
        } else {
            let row = TeamDisplay {
                id,
                team_id: team,
                display,
            };
            Op::Insert {
                model: ModelKind::TeamDisplay,
                id,
                fields: row.to_fields(),
            }
        };
        // From now on this page follows the default it just set.
        if self.fx.team_display.is_none() {
            self.fx.team_display = Some((team, self.fx.display));
        }
        self.fx.display = shown;
        self.mutate(vec![op], cx);
        self.toasts.push((
            i18n::t(i18n::MAC_APP_EVERYONE_NOW_OPENS_THIS_TEAM_WITH).into(),
            Instant::now(),
        ));
        cx.notify();
    }
}
