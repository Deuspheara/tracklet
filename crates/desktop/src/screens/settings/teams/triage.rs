//! Whether a team has a triage queue (synced `TeamTriage` row, admins only).
//!
//! Owns: `render_team_triage`. Entry points: the team detail page.
//! Depends on: `app/actions/triage.rs` (`set_triage_rule`).
use super::*;
use crate::data::TriageRule;
use crate::i18n;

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
                i18n::t(i18n::MAC_SETTINGS_TRIAGE),
                i18n::t(i18n::MAC_SETTINGS_ISSUES_FROM_AGENTS_INTEGRATIONS_AND_NON),
                rule.enabled,
                admin,
                |r| r.enabled = !r.enabled,
            ),
            (
                "switch:triage-priority",
                i18n::t(i18n::MAC_SETTINGS_REQUIRE_APRIORITY),
                i18n::t(i18n::MAC_SETTINGS_AN_ISSUE_NEEDS_APRIORITY_BEFORE),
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
            .child(section_head(i18n::t(i18n::MAC_SETTINGS_TRIAGE), None, cx))
            .child(card(rows, cx))
            .into_any_element()
    }
}
