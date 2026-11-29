//! Whether a team has a triage queue (synced `TeamTriage` row, admins only).
//!
//! Owns: `render_team_triage`. Entry points: the team detail page.
//! Depends on: `app/actions/triage.rs` (`set_triage_rule`).
use super::*;
use crate::data::TriageRule;

impl Tracklet {
    pub(crate) fn render_team_triage(&mut self, team: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let rule = self
            .lookup
            .triage_rules
            .get(&team)
            .copied()
            .unwrap_or_default();
        type Change = fn(&mut TriageRule);
        let rows: [(&str, &str, &str, bool, bool, Change); 2] = [
            (
                "switch:triage",
                "Triage",
                "Issues from agents, integrations and non-members wait to be accepted",
                rule.enabled,
                admin,
                |r| r.enabled = !r.enabled,
            ),
            (
                "switch:triage-priority",
                "Require a priority",
                "An issue needs a priority before it leaves triage",
                rule.require_priority,
                admin && rule.enabled,
                |r| r.require_priority = !r.require_priority,
            ),
        ];
        let rows = rows
            .into_iter()
            .map(|(id, title, desc, on, usable, change)| {
                let switch = toggle(id, on, !usable, cx)
                    .accessibility_label(title)
                    .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                        this.set_triage_rule(team, change, cx)
                    }));
                setting_row(title, Some(desc), switch.into_any_element(), cx).into_any_element()
            })
            .collect();
        div()
            .child(section_head("Triage", None, cx))
            .child(card(rows, cx))
            .into_any_element()
    }
}
