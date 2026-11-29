//! Insights capture states: `--route team|board|my-issues|project-detail|cycle-detail|saved-view
//! --state insights[-segment|-expanded|-estimate|-leadtime|-trend|-menu|-filtered|-empty]`.
//!
//! Owns: `insights_state` and the demo status history it seeds (the fixtures have none, so
//! completion dates would be blank). Not allowed: used outside captures.
use crate::app::{PaletteCmd, Tracklet};
use crate::data::View;
use crate::data::insights::{Dimension, Measure};
use crate::screens::{InsightsChoice, InsightsTab};
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

/// Started and completed history for every done issue, spread deterministically over the days
/// after its creation.
fn seed_history(t: &mut Tracklet) {
    let now = crate::data::display_now_ms();
    let done: Vec<(Uuid, Uuid, i64, Uuid)> = t.sync.read(|c| {
        c.pool
            .all(ModelKind::Issue)
            .filter_map(|r| {
                let state = r.id_field("state_id")?;
                let s = t.lookup.states.get(&state)?;
                (s.kind == STATE_DONE).then(|| (r.id, s.team, r.int("created_at"), state))
            })
            .collect()
    });
    let mut done = done;
    done.sort();
    let mut rows = vec![];
    for (n, (issue, team, created, state)) in done.into_iter().enumerate() {
        let of_kind = |kind: i64| {
            t.lookup.states_by_team.get(&team).and_then(|ids| {
                ids.iter()
                    .copied()
                    .find(|s| t.lookup.states[s].kind == kind)
            })
        };
        let (Some(todo), Some(started)) = (of_kind(STATE_TODO), of_kind(STATE_STARTED)) else {
            continue;
        };
        let n = n as i64;
        let begin = (created + (1 + n * 5 % 11) * DAY).min(now - DAY);
        let end = (begin + (1 + n * 7 % 13) * DAY).min(now - DAY / 4);
        for (k, (at, from, to)) in [(begin, todo, started), (end, started, state)]
            .into_iter()
            .enumerate()
        {
            let id = Uuid::from_u128(900_000 + (n as u128) * 2 + k as u128);
            let mut row = Row::new(
                ModelKind::IssueHistory,
                id,
                IssueHistory {
                    id,
                    team_id: team,
                    issue_id: issue,
                    actor_id: t.me,
                    field: "state_id".into(),
                    from_value: Some(from.to_string()),
                    to_value: Some(to.to_string()),
                    created_at: at,
                }
                .to_fields(),
            );
            row.groups = vec![team];
            rows.push(row);
        }
    }
    t.sync.with_core(|c| c.install_lazy(rows));
}

/// Apply an `insights…` state; false when `state` is not one.
pub(crate) fn insights_state(
    t: &mut Tracklet,
    route: &str,
    state: Option<&str>,
    window: &mut Window,
    cx: &mut Context<Tracklet>,
) -> bool {
    let Some(st) = state.filter(|s| s.starts_with("insights")) else {
        return false;
    };
    match route {
        "board" => {
            if let Some(team) = t.lookup.teams.first().map(|x| x.id) {
                t.set_view(View::Board(team), window, cx);
            }
        }
        "my-issues" => t.set_view(View::MyIssues, window, cx),
        "project-detail" | "cycle-detail" | "saved-view" => {
            let tab = (route == "project-detail").then_some("issues");
            t.proj_capture(route, tab, window, cx);
        }
        _ => {}
    }
    seed_history(t);
    t.on_data(cx);
    t.run_cmd(PaletteCmd::Insights, window, cx);
    // The table keys act on collected facts, which a drawn frame would otherwise provide.
    t.refresh_insights(cx);
    match st {
        "insights-segment" | "insights-expanded" | "insights-keys" => {
            t.set_insights_config(
                |c| {
                    c.slice = Dimension::Assignee;
                    c.segment = Some(Dimension::Status);
                },
                cx,
            );
            if st != "insights-segment" {
                t.insights_move(1, cx);
                t.insights_move(1, cx);
                t.insights_expand(true, cx);
                t.insights_move(1, cx);
            }
        }
        "insights-labels" => t.set_insights_config(
            |c| {
                c.slice = Dimension::Label;
                c.segment = Some(Dimension::Priority);
            },
            cx,
        ),
        "insights-estimate" => t.set_insights_config(
            |c| {
                c.measure = Measure::Estimate;
                c.slice = Dimension::Priority;
                c.segment = Some(Dimension::Project);
            },
            cx,
        ),
        "insights-leadtime" => t.set_insights_config(
            |c| {
                c.measure = Measure::LeadTime;
                c.slice = Dimension::Priority;
            },
            cx,
        ),
        "insights-trend" => t.set_insights_tab(InsightsTab::Trend, cx),
        "insights-menu" => t.choose_insights(InsightsChoice::Slice, cx),
        "insights-filtered" => {
            t.set_insights_config(|c| c.slice = Dimension::Priority, cx);
            t.insights_move(1, cx);
            t.insights_activate(cx);
        }
        "insights-empty" => t.apply_filter(|f, _| f.text = "nothing matches this".into(), cx),
        _ => {}
    }
    true
}
