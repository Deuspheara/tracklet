//! Capture-only server answers of the agent screen (`--route agent [--state chat|chat-top|
//! thinking|writing|approval|ended|off|menu|loading]`): without a state, the page of a new
//! chat. The issues named are the fixture's own.
//!
//! Owns: `Tracklet::agent_capture`. Entry points: called by `harness::capture::routes`.
//! Not allowed: requests.
use super::*;
use crate::services::api_ai::{Approval, Limit};
use crate::services::api_chats::{Block, Chat, ChatSummary, Chats, Step, Turn};
use serde_json::{Value as J, json};
use std::rc::Rc;

const CHAT: Uuid = Uuid::from_u128(0xc4a7);
const HOUR: i64 = 3_600_000;

fn limit(key: &str, value: i64) -> Limit {
    Limit {
        key: key.into(),
        value,
        own: None,
        default: value,
        min: 0,
        max: value,
    }
}

fn step(name: &str, input: J, status: &str, summary: &str, result: J) -> Step {
    Step {
        name: name.into(),
        input,
        status: status.into(),
        call: None,
        summary: Some(summary.into()),
        problem: None,
        result,
        can_undo: false,
        approval: None,
    }
}

fn used(step: Step) -> Block {
    Block::Tool(Box::new(step))
}

fn turn(n: u128, prompt: &str, status: &str, blocks: Vec<Block>) -> Turn {
    let mut turn = Turn::sent(
        Uuid::from_u128(0xc4a7_0000 + n),
        prompt.into(),
        display_now_ms() - HOUR,
    );
    turn.status = status.into();
    turn.blocks = blocks;
    turn.cost_credits = Some(5);
    turn
}

impl Tracklet {
    /// Seed the screen for `--route agent`; false for other routes.
    pub(crate) fn agent_capture(
        &mut self,
        route: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if route != "agent" {
            return false;
        }
        let now = display_now_ms();
        let open = !matches!(state, None | Some("off"));
        self.set_view(View::Agent(open.then_some(CHAT)), window, cx);
        // The credits under the box: `no-credits` shows them used up.
        self.subscription_capture((state == Some("no-credits")).then_some("free"));
        let going = match state {
            Some("writing" | "thinking") => "running",
            Some("approval") => "waiting",
            _ => "done",
        };
        let summary = |n: u128, title: &str, status: &str, ago: i64| ChatSummary {
            id: if n == 0 { CHAT } else { Uuid::from_u128(n) },
            title: title.into(),
            status: status.into(),
            used_at: now - ago,
        };
        let turns = if open && state != Some("loading") {
            self.capture_turns(state)
        } else {
            vec![]
        };
        // A chat is named by what was asked first.
        let title = turns
            .first()
            .map_or("What should be done next?", |t| &t.prompt);
        let chats = Chats {
            chats: vec![
                summary(0, title, going, 60_000),
                summary(1, "Summarise where each project stands", "done", 2 * HOUR),
                summary(
                    2,
                    "Create an issue: retry failed uploads",
                    "done",
                    26 * HOUR,
                ),
                summary(3, "Which issues block the release?", "failed", 70 * HOUR),
                summary(
                    4,
                    "Link pull request acme/app#12 to ENG-4",
                    "done",
                    400 * HOUR,
                ),
            ],
            unavailable: (state == Some("off")).then(|| "this server has no model API key".into()),
            limits: vec![limit("run_minutes", 15), limit("run_cost_cents", 150)],
        };
        let seq = self.agent.chats.begin();
        self.agent.chats.finish(seq, Ok(vec![chats]));
        if !open || state == Some("loading") {
            return true;
        }
        let chat = Chat {
            id: CHAT,
            turns,
            batch: 50,
        };
        let seq = self.agent.chat.begin();
        self.agent.chat.finish(seq, Ok(vec![Rc::new(chat)]));
        if state != Some("chat-top") {
            self.agent.scroll.scroll_to_bottom();
        }
        self.agent.menu = state == Some("menu");
        true
    }

    /// Some of the fixture's issues, as a search answers them.
    fn capture_issues(&self, count: usize) -> Vec<J> {
        let lookup = self.lookup.clone();
        let ids: Vec<Uuid> = self.sync.read(|c| {
            let team = lookup.teams.first().map(|t| t.id).unwrap_or_default();
            let mut ids: Vec<(i64, Uuid)> = c
                .pool
                .by_index(ModelKind::Issue, "team_id", team)
                .map(|r| (r.int("number"), r.id))
                .collect();
            ids.sort_unstable();
            ids.into_iter().map(|(_, id)| id).collect()
        });
        self.sync.read(|c| {
            ids.iter()
                .filter_map(|id| c.pool.get(ModelKind::Issue, *id))
                .filter_map(|r| {
                    let state = lookup.states.get(&r.id_field("state_id")?)?;
                    // Open work only, as "what next" looks at it.
                    (0..=2).contains(&state.kind).then(|| {
                        let project = r.id_field("project_id");
                        let project =
                            project.and_then(|p| lookup.projects.iter().find(|x| x.id == p));
                        json!({
                            "identifier": lookup.identifier(r),
                            "title": r.str("title"),
                            "state": {"name": state.name, "kind": state.kind},
                            "priority": r.int("priority"),
                            "assignee": r.id_field("assignee_id").map(|u| lookup.user_name(u)),
                            "project": project.map(|p| p.name.clone()),
                        })
                    })
                })
                .take(count)
                .collect()
        })
    }

    fn capture_turns(&mut self, state: Option<&str>) -> Vec<Turn> {
        let issues = self.capture_issues(9);
        let of = |i: usize| {
            issues
                .get(i)
                .and_then(|v| v["identifier"].as_str())
                .unwrap_or("ENG-1")
                .to_string()
        };
        let projects: Vec<J> = self
            .lookup
            .projects
            .iter()
            .take(3)
            .zip([("started", 7, 12), ("planned", 0, 5), ("started", 3, 9)])
            .map(|(p, (status, done, all))| {
                json!({"name": p.name, "status": status, "done": done, "issues": all})
            })
            .collect();
        let searched = step(
            "search_issues",
            json!({"query": "urgent"}),
            "done",
            "Search issues for \u{201c}urgent\u{201d}.",
            json!({"issues": issues, "total": 14}),
        );
        let answer = format!(
            "Start with **{}**: it is in progress and two others wait for it.\n\n\
             ### Then\n\n\
             1. {} \u{2014} small, and ready to pick up\n\
             2. {} \u{2014} needs a decision on the *empty state* first\n\n\
             | Issue | Why now | Effort |\n|---|---|---|\n\
             | {} | Blocks the release | Medium |\n| {} | Asked for twice | Small |\n\n\
             To try the fix locally:\n\n```\ncargo test -p worker retries\n```\n\n\
             > The notes are in https://example.com/notes.",
            of(0),
            of(1),
            of(2),
            of(0),
            of(3),
        );
        let first = turn(
            1,
            "What should be done next? Look at what is open and urgent.",
            "done",
            vec![
                Block::Thinking(
                    "They want a short order of work. I will look at the open, urgent issues \
                     first, then at which of them block others."
                        .into(),
                ),
                used(searched),
                Block::Text(answer),
            ],
        );
        match state {
            Some("thinking") => {
                let mut thinking = turn(2, "And where does each project stand?", "running", vec![]);
                thinking.live = vec![Block::Thinking(
                    "Two projects are moving. I should say which one is at risk and why, and \
                     keep it to a few lines"
                        .into(),
                )];
                thinking.cost_credits = None;
                vec![first, thinking]
            }
            Some("writing") => {
                let mut writing = turn(
                    2,
                    "And where does each project stand?",
                    "running",
                    vec![used(step(
                        "list_projects",
                        json!({}),
                        "done",
                        "List the projects.",
                        json!({"projects": projects}),
                    ))],
                );
                writing.live = vec![
                    Block::Thinking(
                        "Two projects are moving. I should say which one is at risk and why, \
                         and keep it to a few lines"
                            .into(),
                    ),
                    Block::Text("Two are moving and one has not started. The one to watch".into()),
                ];
                writing.cost_credits = None;
                vec![first, writing]
            }
            Some("approval") => {
                let mut created = step(
                    "create_issue",
                    json!({"title": "Retry failed uploads"}),
                    "done",
                    "Create an issue \u{201c}Retry failed uploads\u{201d}.",
                    json!({"issue": {
                        "identifier": of(0), "title": "Retry failed uploads",
                        "state": {"name": "Todo", "kind": 1}, "assignee": "Ada Moreau",
                        "description": "Uploads that fail on slow links are not tried again, \
                                        so files are lost without a word.",
                        "labels": ["bug", "sync"],
                    }}),
                );
                created.call = Some(Uuid::from_u128(0xca11));
                created.can_undo = true;
                let id = Uuid::from_u128(0xa9);
                let mut waits = step(
                    "delete_issue",
                    json!({"issue": of(4)}),
                    "waiting",
                    "Delete the old report of the same problem.",
                    J::Null,
                );
                waits.approval = Some(Approval {
                    id,
                    why: "destructive".into(),
                    summary: format!("Delete {} \u{201c}Uploads sometimes vanish\u{201d}.", of(4)),
                    effect: "destructive".into(),
                    run: Some(Uuid::from_u128(0xc4a7_0002)),
                    requested_for: self.me,
                    requested_name: None,
                    expires_at: display_now_ms() + 6 * 24 * HOUR,
                    hidden: false,
                });
                let asked = turn(
                    2,
                    "Create an issue for the failing uploads and delete the old report.",
                    "waiting",
                    vec![
                        used(created),
                        Block::Text(format!(
                            "Created {}. Deleting the old report needs your approval.",
                            of(0)
                        )),
                        used(waits),
                    ],
                );
                vec![asked]
            }
            Some("ended") => {
                let mut stopped = turn(
                    2,
                    "Go through every pull request.",
                    "failed",
                    vec![
                        used(step(
                            "list_projects",
                            json!({}),
                            "done",
                            "List the projects.",
                            json!({"projects": projects}),
                        )),
                        used(step(
                            "list_teams",
                            json!({}),
                            "done",
                            "List the teams.",
                            json!({"teams": [{"key": "ENG", "name": "Engineering"},
                                         {"key": "DES", "name": "Design"}]}),
                        )),
                    ],
                );
                stopped.problem = Some("the run reached its limit of 150 credits".into());
                stopped.stopped_by = Some("run_cost_cents".into());
                let mut refused = step(
                    "comment",
                    json!({"issue": of(1)}),
                    "failed",
                    "Comment on the issue.",
                    J::Null,
                );
                refused.problem = Some("you cannot write in that team".into());
                let mut cancelled =
                    turn(3, "Say so on the issue.", "cancelled", vec![used(refused)]);
                cancelled.cost_credits = Some(1);
                self.agent.chosen.insert((cancelled.id, 0), true);
                vec![stopped, cancelled]
            }
            _ => vec![first],
        }
    }
}
