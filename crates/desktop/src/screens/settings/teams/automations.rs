//! When a team's issues close and archive by themselves (synced `TeamAutomation` row, admins
//! only; the server acts on it).
//!
//! Owns: `render_team_automations`, `set_team_automation`, `team_automation`.
//! Entry points: the team detail page.
use super::*;
use crate::i18n;

/// The periods offered, in days (0 = never).
const PERIODS: [(i64, i18n::Msg); 5] = [
    (0, i18n::MAC_SETTINGS_PERIOD_OFF),
    (30, i18n::MAC_SETTINGS_PERIOD_ONE_MONTH),
    (90, i18n::MAC_SETTINGS_PERIOD_THREE_MONTHS),
    (180, i18n::MAC_SETTINGS_PERIOD_SIX_MONTHS),
    (365, i18n::MAC_SETTINGS_PERIOD_ONE_YEAR),
];

/// One of the two rules of a team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Automation {
    Close,
    Archive,
}

impl Automation {
    fn field(self) -> &'static str {
        match self {
            Automation::Close => "close_after_days",
            Automation::Archive => "archive_after_days",
        }
    }
}

impl Tracklet {
    /// The days of `rule` for `team` (0 when it never applies).
    pub(crate) fn team_automation(&self, team: Uuid, rule: Automation) -> i64 {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::TeamAutomation, team_automation_id(team))
                .map_or(0, |r| r.int(rule.field()))
        })
    }

    pub(crate) fn set_team_automation(
        &mut self,
        team: Uuid,
        rule: Automation,
        days: i64,
        cx: &mut Context<Self>,
    ) {
        if self.settings_my_role() < ROLE_ADMIN || self.team_automation(team, rule) == days {
            return;
        }
        let id = team_automation_id(team);
        let exists = self
            .sync
            .read(|c| c.pool.get(ModelKind::TeamAutomation, id).is_some());
        let op = if exists {
            Op::Update {
                model: ModelKind::TeamAutomation,
                id,
                fields: Fields::from([(rule.field().to_string(), Value::Int(days))]),
            }
        } else {
            let of = |r| if r == rule { days } else { 0 };
            let row = TeamAutomation {
                id,
                team_id: team,
                close_after_days: of(Automation::Close),
                archive_after_days: of(Automation::Archive),
            };
            Op::Insert {
                model: ModelKind::TeamAutomation,
                id,
                fields: model::Entity::to_fields(&row),
            }
        };
        self.mutate(vec![op], cx);
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_AUTOMATION_SAVED));
    }

    pub(crate) fn render_team_automations(
        &mut self,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let rows = [
            (
                Automation::Close,
                i18n::t(i18n::MAC_SETTINGS_CLOSE_STALE_ISSUES),
                i18n::t(i18n::MAC_SETTINGS_OPEN_ISSUES_NOBODY_CHANGED_MOVE_TO),
            ),
            (
                Automation::Archive,
                i18n::t(i18n::MAC_SETTINGS_ARCHIVE_CLOSED_ISSUES),
                i18n::t(i18n::MAC_SETTINGS_DONE_AND_CANCELED_ISSUES_LEAVE_LISTS),
            ),
        ];
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(n, (rule, title, what))| {
                let current = self.team_automation(team, rule);
                let desc = if admin {
                    what.to_string()
                } else {
                    i18n::fill(i18n::t(i18n::MAC_SETTINGS_ADMINS_ONLY), "what", what)
                };
                let id = ["seg-auto-close", "seg-auto-archive"][n];
                let mut bar = segmented_bar(id, cx);
                for (i, (days, name)) in PERIODS.into_iter().enumerate() {
                    let seg = segment((id, i), i18n::t(name), current == days, cx);
                    let seg = if admin {
                        seg.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.set_team_automation(team, rule, days, cx)
                        }))
                    } else {
                        seg.cursor_default().opacity(0.5)
                    };
                    bar = bar.child(seg);
                }
                setting_row(title, Some(&desc), bar.into_any_element(), cx).into_any_element()
            })
            .collect();
        div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_AUTOMATIONS),
                Some(i18n::t(i18n::MAC_SETTINGS_ISSUES_IN_ARUNNING_CYCLE_OR)),
                cx,
            ))
            .child(card(rows, cx))
            .into_any_element()
    }
}
