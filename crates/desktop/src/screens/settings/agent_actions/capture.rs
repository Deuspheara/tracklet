//! Capture-only server answers and open states of the agent actions page
//! (`--route settings-agents [--state agents-run|agents-empty|agents-off|agents-rules|
//! agents-limit|agents-menu]`).
//!
//! Owns: `Tracklet::agent_actions_capture`. Entry points: called by `settings_capture`.
//! Not allowed: requests.
use super::super::*;
use crate::services::api_ai::{
    AgentOverview, AgentRules, Approval, Call, Limit, PullAccess, Run, RunDetail,
};

const PROMPT: &str = "Link the open pull requests to their issues and tell the authors.";

fn limits() -> Vec<Limit> {
    [
        ("run_cost_cents", 150, Some(150), 200, 1),
        ("run_minutes", 15, None, 15, 1),
        ("run_turns", 20, None, 20, 1),
        ("run_tokens", 400_000, None, 400_000, 1),
        ("day_tokens", 2_000_000, None, 2_000_000, 1),
        ("run_rows", 5, None, 5, 0),
        ("hour_rows", 20, None, 20, 0),
        ("batch_rows", 50, None, 50, 1),
    ]
    .into_iter()
    .map(|(key, value, own, max, min)| Limit {
        key: key.into(),
        value,
        own,
        default: max,
        min,
        max,
    })
    .collect()
}

impl Tracklet {
    /// Seed the page and open what `state` names.
    pub(crate) fn agent_actions_capture(
        &mut self,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = display_now_ms();
        let empty = state == Some("agents-empty");
        let off = state == Some("agents-off");
        let me = self.me;
        let (run, stopped) = (Uuid::from_u128(901), Uuid::from_u128(902));
        let approval = |n: u128, why: &str, effect: &str, summary: &str| Approval {
            id: Uuid::from_u128(n),
            why: why.into(),
            summary: summary.into(),
            effect: effect.into(),
            run: Some(run),
            requested_for: me,
            requested_name: None,
            expires_at: now + 6 * 86_400_000,
            hidden: false,
        };
        let approvals = vec![
            approval(
                1,
                "external",
                "external",
                "Link pull request acme/app#12 \u{201c}Retry uploads\u{201d} (open) to ENG-4 \
                 \u{201c}Uploads fail on slow links\u{201d}.\nThen post this comment on the \
                 pull request, which cannot be undone:\nTracked in ENG-4.",
            ),
            approval(
                2,
                "limit",
                "write",
                "Link pull request acme/app#13 \u{201c}Cache the index\u{201d} (open) to ENG-6 \
                 \u{201c}Search is slow\u{201d}.",
            ),
        ];
        let calls = vec![Call {
            id: Uuid::from_u128(11),
            tool: "link_pr_to_issue".into(),
            status: "done".into(),
            summary: Some(
                "Link pull request acme/app#11 \u{201c}Faster search\u{201d} (merged) to ENG-2 \
                 \u{201c}Search is slow\u{201d}."
                    .into(),
            ),
            problem: None,
            on_behalf_of: me,
            on_behalf_name: None,
            can_undo: true,
            created_at: now - 3_600_000,
        }];
        let runs = vec![
            Run {
                id: run,
                prompt: PROMPT.into(),
                status: "waiting".into(),
                summary: None,
                problem: None,
                stopped_by: None,
                cost_micro_usd: 61_000,
                created_at: now - 300_000,
            },
            Run {
                id: stopped,
                prompt: "Go through every pull request of the last month.".into(),
                status: "failed".into(),
                summary: None,
                problem: Some("the run reached its money limit of $1.50".into()),
                stopped_by: Some("run_cost_cents".into()),
                cost_micro_usd: 1_512_000,
                created_at: now - 7_200_000,
            },
        ];
        let page = AgentOverview {
            rules: AgentRules {
                enabled: true,
                confirm_writes: false,
                pull_requests: PullAccess::GithubTeams,
                link_without_approval: Some(false),
                batch: 50,
                limits: limits(),
            },
            runs_unavailable: off.then(|| "this server has no model API key".into()),
            approvals: if empty || off { vec![] } else { approvals },
            calls: if empty || off { vec![] } else { calls },
            runs: if empty || off { vec![] } else { runs },
        };
        let overview = &mut self.settings.agents.overview;
        let seq = overview.begin();
        overview.finish(seq, Ok(vec![page]));
        match state {
            Some("agents-run") => {
                self.settings.agents.open = Some(run);
                let detail = &mut self.settings.agents.detail;
                let seq = detail.begin();
                let line = |role: &str, text: &str| (role.to_string(), text.to_string());
                detail.finish(
                    seq,
                    Ok(vec![RunDetail {
                        id: run,
                        status: "waiting".into(),
                        model: "claude-opus-5-5".into(),
                        turns: 3,
                        tokens: 18_420,
                        cost_micro_usd: 61_000,
                        working_ms: 42_000,
                        max_turns: 20,
                        max_tokens: 400_000,
                        max_cost_cents: 150,
                        max_minutes: 15,
                        said: vec![
                            line("user", PROMPT),
                            line("assistant", "Used get_issue"),
                            line("assistant", "Used link_pr_to_issue"),
                        ],
                    }]),
                );
            }
            Some("agents-limit") => self.open_agent_limit("run_cost_cents", window, cx),
            Some("agents-menu") => self.settings.menu = Some(Menu::PullAccess),
            _ => {}
        }
    }
}
