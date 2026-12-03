//! Which of the open connector's resources each team takes: all of them (the default), or the
//! ones switched on.
//!
//! Owns: `render_connector_teams`.
//! Entry points: called by `render_connector_body`.
//! Depends on: `services::api_connectors`, `widgets`.
use super::super::*;
use super::probed;
use crate::services::api_connectors::{ConnectorStatus, TeamChoice};
use gpui::Div;

/// The resources a team takes after switching `resource` on or off.
pub(crate) fn switched(choice: &[String], resource: &str, on: bool) -> Vec<String> {
    let mut kept: Vec<String> = choice
        .iter()
        .filter(|r| !r.eq_ignore_ascii_case(resource))
        .cloned()
        .collect();
    if on {
        kept.push(resource.to_string());
    }
    kept
}

impl Tracklet {
    pub(super) fn render_connector_teams(
        &mut self,
        s: &ConnectorStatus,
        cx: &mut Context<Self>,
    ) -> Div {
        let (one, many) = s.info.words();
        let rule = if s.info.default_all {
            "A team takes all of them unless you choose."
        } else {
            "A team takes none unless you choose."
        };
        // Everyone in a Slack channel reads what is posted there.
        let who = if s.info.id == "slack" {
            format!(" Everyone in a chosen {one} reads the titles of that team's issues.")
        } else {
            String::new()
        };
        let hint = format!("Which {many} each team takes. {rule}{who}");
        let cards: Vec<AnyElement> = s
            .choices
            .iter()
            .map(|team| {
                div()
                    .mb(px(12.))
                    .child(self.render_connector_team(s, team, &many, cx))
                    .into_any_element()
            })
            .collect();
        div()
            .child(section_head("Teams", Some(&hint), cx))
            .children(cards)
    }

    fn render_connector_team(
        &self,
        s: &ConnectorStatus,
        team: &TeamChoice,
        many: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = team.id;
        // Where a team takes none until it chooses, there is no "all" to switch to.
        let default_all = s.info.default_all;
        let all = default_all && team.resources.is_none();
        let switch = toggle(eid("connector-team", id), all, false, cx)
            .accessibility_label(format!("All {many} for {}", team.name))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.choose_team_resources(id, if all { Some(vec![]) } else { None }, cx)
            }));
        let state = match &team.resources {
            None if default_all => format!("All {many}"),
            None => "None".to_string(),
            Some(chosen) if chosen.is_empty() && !default_all => "None".to_string(),
            Some(chosen) => format!("{} chosen", chosen.len()),
        };
        let head = if default_all {
            probed(switch, format!("connector-team-{}", team.name)).into_any_element()
        } else {
            div().into_any_element()
        };
        let mut rows = vec![setting_row(&team.name, Some(&state), head, cx).into_any_element()];
        let none = Vec::new();
        let chosen = match &team.resources {
            Some(chosen) => Some(chosen),
            None if !default_all => Some(&none),
            None => None,
        };
        if let Some(chosen) = chosen {
            if s.resources.is_empty() {
                rows.push(
                    setting_row(
                        "Nothing read yet",
                        Some("Connect an account first."),
                        div().into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                );
            }
            for (n, resource) in s.resources.iter().enumerate() {
                let on = chosen.iter().any(|r| r.eq_ignore_ascii_case(resource));
                let next = switched(chosen, resource, !on);
                let pick = toggle(
                    SharedString::from(format!("connector-pick-{id}-{n}")),
                    on,
                    false,
                    cx,
                )
                .accessibility_label(format!("{} for {}", s.shown(resource), team.name))
                .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                    this.choose_team_resources(id, Some(next.clone()), cx)
                }));
                rows.push(
                    setting_row(&s.shown(resource), None, pick.into_any_element(), cx)
                        .into_any_element(),
                );
            }
        }
        card(rows, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::switched;

    #[test]
    fn switching_keeps_each_name_once_whatever_its_case() {
        let chosen = vec!["Alpha".to_string(), "beta".to_string()];
        assert_eq!(switched(&chosen, "alpha", false), ["beta"]);
        assert_eq!(switched(&chosen, "gamma", true), ["Alpha", "beta", "gamma"]);
        assert_eq!(switched(&chosen, "BETA", true), ["Alpha", "BETA"]);
    }
}
