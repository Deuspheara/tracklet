//! Which of the open connector's resources each team takes: all of them (the default), or the
//! ones switched on.
//!
//! Owns: `render_connector_teams`.
//! Entry points: called by `render_connector_body`.
//! Depends on: `services::api_connectors`, `widgets`.
use super::super::*;
use super::probed;
use crate::i18n;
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
            i18n::t(i18n::MAC_INTEGRATIONS_A_TEAM_TAKES_ALL_OF_THEM)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_A_TEAM_TAKES_NONE_UNLESS_YOU)
        };
        // Everyone in a Slack channel reads what is posted there.
        let who = if s.info.id == "slack" {
            format!(
                " {}",
                i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_CHOSEN_READS), "one", one)
            )
        } else {
            String::new()
        };
        let hint = i18n::fill(
            &i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_WHICH_EACH), "many", &many),
                "rule",
                rule,
            ),
            "who",
            &who,
        );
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
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_TEAMS),
                Some(&hint),
                cx,
            ))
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
            .accessibility_label(i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_ALL_MANY), "many", many),
                "team",
                &team.name,
            ))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.choose_team_resources(id, if all { Some(vec![]) } else { None }, cx)
            }));
        let state = match &team.resources {
            None if default_all => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_ALL_OF), "many", many),
            None => i18n::t(i18n::MAC_INTEGRATIONS_NONE).to_string(),
            Some(chosen) if chosen.is_empty() && !default_all => {
                i18n::t(i18n::MAC_INTEGRATIONS_NONE).to_string()
            }
            Some(chosen) => chosen_count(chosen.len()),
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
                        i18n::t(i18n::MAC_INTEGRATIONS_NOTHING_READ_YET),
                        Some(i18n::t(i18n::MAC_INTEGRATIONS_CONNECT_AN_ACCOUNT_FIRST)),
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
                .accessibility_label(i18n::fill(
                    &i18n::fill(
                        i18n::t(i18n::MAC_INTEGRATIONS_SHOWN_FOR),
                        "what",
                        s.shown(resource),
                    ),
                    "team",
                    &team.name,
                ))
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

/// "1 choisi", "3 choisis": French takes the singular for one and for none.
fn chosen_count(count: usize) -> String {
    let words = if count > 1 {
        i18n::MAC_INTEGRATIONS_COUNT_CHOSEN
    } else {
        i18n::MAC_INTEGRATIONS_COUNT_CHOSEN_ONE
    };
    i18n::fill(i18n::t(words), "count", count)
}

#[cfg(test)]
mod tests {
    use super::{chosen_count, switched};

    #[test]
    fn the_chosen_count_reads_for_one_and_for_several() {
        assert_eq!(chosen_count(1), "1 chosen");
        assert_eq!(chosen_count(3), "3 chosen");
    }

    #[test]
    fn switching_keeps_each_name_once_whatever_its_case() {
        let chosen = vec!["Alpha".to_string(), "beta".to_string()];
        assert_eq!(switched(&chosen, "alpha", false), ["beta"]);
        assert_eq!(switched(&chosen, "gamma", true), ["Alpha", "beta", "gamma"]);
        assert_eq!(switched(&chosen, "BETA", true), ["Alpha", "BETA"]);
    }
}
