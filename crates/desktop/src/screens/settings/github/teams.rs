//! Which teams the integration may link and move, and where each move goes.
//!
//! Owns: `render_github_teams` and the status menus.
//! Entry points: called by `render_github_page`.
//! Depends on: `services::api_github`, `widgets` (`settings_menu`).
use super::super::*;
use super::probed;
use crate::services::api_github::{GithubTeam, RuleSlot};
use gpui::Div;

const STAY: &str = "Don\u{2019}t move";

fn describe(slot: RuleSlot) -> (&'static str, &'static str) {
    match slot {
        RuleSlot::Start => ("Work starts", "A branch is pushed or a draft is opened"),
        RuleSlot::Review => ("In review", "A pull request is ready for review"),
        RuleSlot::Merge => ("Merged", "Everything that closes the issue is merged"),
    }
}

/// The key of a status menu's trigger.
fn trigger_key(team: &GithubTeam, slot: RuleSlot) -> String {
    format!("gh-move-{}-{}", team.key, slot.field())
}

impl Tracklet {
    pub(super) fn render_github_teams(
        &mut self,
        teams: &[GithubTeam],
        cx: &mut Context<Self>,
    ) -> Div {
        let cards: Vec<AnyElement> = teams
            .iter()
            .map(|team| {
                div()
                    .mb(px(12.))
                    .child(self.render_github_team(team, cx))
                    .into_any_element()
            })
            .collect();
        let none = teams.iter().all(|t| !t.enabled);
        let hint = if none {
            "Nothing is linked or moved until you turn a team on."
        } else {
            "Statuses only move forward, never out of a done or canceled status."
        };
        let menu = match self.settings.menu.clone() {
            Some(Menu::GithubMove(team, slot)) => teams
                .iter()
                .find(|t| t.id == team)
                .and_then(|t| self.render_github_menu(t, slot, cx)),
            _ => None,
        };
        div()
            .child(section_head("Teams", Some(hint), cx))
            .children(cards)
            .children(menu)
    }

    fn render_github_team(&self, team: &GithubTeam, cx: &mut Context<Self>) -> Div {
        let (id, on) = (team.id, team.enabled);
        let switch = toggle(eid("gh-team", id), on, false, cx)
            .accessibility_label(format!("{} ({})", team.name, team.key))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_github_team(id, !on, None, cx)
            }));
        let state = if on {
            "Issues of this team are linked and moved"
        } else {
            "Off: its issues are never touched"
        };
        let mut rows = vec![
            setting_row(
                &format!("{} ({})", team.name, team.key),
                Some(state),
                probed(switch, format!("gh-team-{}", team.key)).into_any_element(),
                cx,
            )
            .into_any_element(),
        ];
        if on {
            for slot in RuleSlot::ALL {
                rows.push(self.render_github_move(team, slot, cx));
            }
        }
        card(rows, cx)
    }

    fn render_github_move(
        &self,
        team: &GithubTeam,
        slot: RuleSlot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, desc) = describe(slot);
        let menu = Menu::GithubMove(team.id, slot);
        let open = self.settings.menu.as_ref() == Some(&menu);
        let key = trigger_key(team, slot);
        let label = team
            .target(slot)
            .map_or(STAY.to_string(), |s| s.name.clone());
        let id = SharedString::from(key.clone());
        let select = select_button(id, label, Some(180.), open, cx)
            .child(ui::trigger_bounds(key))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.menu = (!open).then(|| menu.clone());
                cx.notify();
            }));
        setting_row(title, Some(desc), select.into_any_element(), cx).into_any_element()
    }

    fn render_github_menu(
        &self,
        team: &GithubTeam,
        slot: RuleSlot,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let current = team.target(slot).map(|s| s.id);
        let id = team.id;
        let choices = std::iter::once((None, STAY.to_string())).chain(
            team.states
                .iter()
                .filter(|s| s.kind != STATE_CANCELED)
                .map(|s| (Some(s.id), s.name.clone())),
        );
        let items = choices
            .enumerate()
            .map(|(i, (state, name))| {
                settings_menu_item(
                    ("gh-state", i),
                    name,
                    false,
                    Some(state == current),
                    cx,
                    move |this, _, cx| this.set_github_team(id, true, Some((slot, state)), cx),
                )
            })
            .collect();
        settings_menu(
            "Workflow state",
            &trigger_key(team, slot),
            200.,
            true,
            items,
            cx,
        )
    }
}
