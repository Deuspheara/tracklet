//! Whether started or completed issues join the team's current cycle (synced `CycleAutoAdd`,
//! admins only; the server does it).
//!
//! Owns: `render_team_cycle_auto_add`. Entry points: the team detail page.
//! Depends on: `app/actions/cycle_extras.rs`.
use super::*;
use crate::i18n;

impl Tracklet {
    pub(crate) fn render_team_cycle_auto_add(
        &mut self,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let (started, completed) = self.cycle_auto_add(team);
        let rows = [
            (
                "switch:cycle-add-started",
                i18n::t(i18n::MAC_SETTINGS_ADD_STARTED_ISSUES),
                i18n::t(i18n::MAC_SETTINGS_AN_ISSUE_STARTED_WITHOUT_ACYCLE),
                started,
                (!started, completed),
            ),
            (
                "switch:cycle-add-completed",
                i18n::t(i18n::MAC_SETTINGS_ADD_COMPLETED_ISSUES),
                i18n::t(i18n::MAC_SETTINGS_AN_ISSUE_COMPLETED_WITHOUT_ACYCLE),
                completed,
                (started, !completed),
            ),
        ]
        .into_iter()
        .map(|(id, title, desc, on, next)| {
            let switch = toggle(id, on, !admin, cx)
                .accessibility_label(title)
                .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                    this.set_cycle_auto_add(team, next, cx)
                }));
            setting_row(title, Some(desc), switch.into_any_element(), cx).into_any_element()
        })
        .collect();
        div()
            .child(section_head(i18n::t(i18n::MAC_SETTINGS_CYCLES), None, cx))
            .child(card(rows, cx))
            .into_any_element()
    }
}
