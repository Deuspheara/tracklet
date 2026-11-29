//! When a team's issues close and archive by themselves (synced `TeamAutomation` row, admins
//! only; the server acts on it).
//!
//! Owns: `render_team_automations`, `set_team_automation`, `team_automation`.
//! Entry points: the team detail page.
use super::*;

/// The periods offered, in days (0 = never).
const PERIODS: [(i64, &str); 5] = [
    (0, "Off"),
    (30, "1 month"),
    (90, "3 months"),
    (180, "6 months"),
    (365, "1 year"),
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
        self.settings_toast("Automation saved");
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
                "Close stale issues",
                "Open issues nobody changed move to Canceled",
            ),
            (
                Automation::Archive,
                "Archive closed issues",
                "Done and canceled issues leave lists after a quiet period",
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
                    format!("{what}. Only admins can change this.")
                };
                let id = ["seg-auto-close", "seg-auto-archive"][n];
                let mut bar = segmented_bar(id, cx);
                for (i, (days, name)) in PERIODS.into_iter().enumerate() {
                    let seg = segment((id, i), name, current == days, cx);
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
                "Automations",
                Some("Issues in a running cycle or an unfinished project are left alone."),
                cx,
            ))
            .child(card(rows, cx))
            .into_any_element()
    }
}
