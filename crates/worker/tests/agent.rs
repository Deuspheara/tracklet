//! Agent runs end to end: a real worker and Temporal, the server, a stand-in GitHub and a
//! stand-in for the model API that answers from a script.
#[macro_use]
mod common;
#[path = "agent/stand_in.rs"]
mod stand_in;

use common::*;
use connectors::fake::Pull;
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use stand_in::Model;
use std::time::Duration;
use temporalio_client::{UntypedWorkflow, WorkflowFetchHistoryOptions};
use temporalio_sdk::workflow_replayer::{WorkflowReplayer, WorkflowReplayerOptions};
use worker::workflows::agent::AgentRun;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/agent_run.json");

fn use_tool(id: &str, name: &str, input: J) -> J {
    json!({ "type": "tool_use", "id": id, "name": name, "input": input })
}

fn link(id: &str, issue: &str, pr: i64, comment: Option<&str>) -> J {
    let mut input = json!({ "issue": issue, "pull_request": format!("{REPO}#{pr}") });
    if let Some(comment) = comment {
        input["comment"] = json!(comment);
    }
    use_tool(id, "link_pr_to_issue", input)
}

async fn setup(pool: PgPool, model: &Model) -> Rig {
    let url = model.start().await;
    let rig = rig_with(pool, 43_200, 2, Some(url)).await;
    rig.connect().await;
    for n in 1..=2 {
        rig.fake
            .put_pull(REPO, Pull::open(n, "a change", &format!("b{n}")));
    }
    rig
}

async fn ask(rig: &Rig, prompt: &str) -> String {
    let path = format!("/workspaces/{}/ai/runs", rig.ws);
    let started = rig
        .call(Method::POST, &path, json!({ "prompt": prompt }))
        .await;
    started["id"].as_str().unwrap().to_string()
}

async fn run(rig: &Rig, id: &str) -> J {
    let path = format!("/workspaces/{}/ai/runs/{id}", rig.ws);
    rig.call(Method::GET, &path, J::Null).await
}

/// Wait for the one approval pending, and answer it.
async fn pending(rig: &Rig) -> J {
    let path = format!("/workspaces/{}/ai", rig.ws);
    for _ in 0..300 {
        let overview = rig.call(Method::GET, &path, J::Null).await;
        if let Some(approval) = overview["approvals"].as_array().and_then(|a| a.first()) {
            return approval.clone();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing ever waited");
}

async fn decide(rig: &Rig, approval: &J, approve: bool) {
    let path = format!(
        "/workspaces/{}/ai/approvals/{}",
        rig.ws,
        approval["id"].as_str().unwrap()
    );
    rig.call(Method::POST, &path, json!({ "approve": approve }))
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_reads_waits_for_approval_and_acts_once(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    // Reasoning blocks are sent back exactly as they came.
    let first = json!([
        { "type": "thinking", "thinking": "", "signature": "sig-1" },
        use_tool("toolu_1", "get_issue", json!({ "issue": "ENG-1" })),
    ]);
    model.then("tool_use", first.clone());
    model.then(
        "tool_use",
        json!([link("toolu_2", "ENG-1", 1, Some("Tracked in ENG-1."))]),
    );
    model.then(
        "end_turn",
        json!([{ "type": "text", "text": "Linked the pull request and commented." }]),
    );

    let id = ask(&rig, "Link pull request 1 to ENG-1 and tell its author.").await;
    let approval = pending(&rig).await;
    assert_eq!(approval["tool"], "link_pr_to_issue");
    assert_eq!(approval["effect"], "external");
    eventually!(
        "the run shows as waiting",
        run(&rig, &id).await["status"] == "waiting"
    );
    assert!(rig.fake.comments(REPO, 1).is_empty());
    assert!(rig.links(1).await.is_empty());

    decide(&rig, &approval, true).await;
    eventually!("the run is done", run(&rig, &id).await["status"] == "done");
    let done = run(&rig, &id).await;
    assert_eq!(done["summary"], "Linked the pull request and commented.");
    assert_eq!(done["turns"], 3);
    assert_eq!(done["tokens"], 360);
    assert_eq!(rig.links(1).await, [GIT_OPEN]);
    assert_eq!(rig.fake.comments(REPO, 1).len(), 1);

    let requests = model.requests();
    assert_eq!(requests.len(), 3);
    for (headers, body) in &requests {
        assert_eq!(headers["anthropic-version"], "2026-10-21");
        assert_eq!(headers["anthropic-beta"], "server-side-fallback-2026-07-01");
        assert_eq!(headers["x-api-key"], "test-key");
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["output_config"]["effort"], "medium");
        assert!(body.get("tool_choice").is_none());
        assert_eq!(
            body["thinking"],
            json!({ "type": "adaptive", "display": "summarized" })
        );
        assert_eq!(body["stream"], true);
        // The same tools, in the same order, every turn.
        assert_eq!(body["tools"], requests[0].1["tools"]);
        assert_eq!(body["system"], requests[0].1["system"]);
    }
    let names: Vec<&str> = requests[0].1["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    // Its own three and the tracker's, by name: a stable order keeps the model's cache warm.
    assert!(names.is_sorted(), "{names:?}");
    for name in [
        "get_issue",
        "link_pr_to_issue",
        "search_issues",
        "create_issue",
        "comment",
    ] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    // History only grows: each request begins with the one before.
    for pair in requests.windows(2) {
        let before = pair[0].1["messages"].as_array().unwrap();
        let after = pair[1].1["messages"].as_array().unwrap();
        assert_eq!(&after[..before.len()], &before[..]);
    }
    let last = &requests[2].1["messages"];
    assert_eq!(last[1]["content"], first);
    assert_eq!(last[2]["content"][0]["tool_use_id"], "toolu_1");
    assert_eq!(last[4]["content"][0]["tool_use_id"], "toolu_2");
    assert_eq!(last[4]["content"][0]["is_error"], false);
    let models: Vec<Option<String>> =
        sqlx::query_scalar("SELECT model FROM ai_messages WHERE role = 'assistant' ORDER BY seq")
            .fetch_all(&rig.st.pg)
            .await
            .unwrap();
    assert_eq!(models, vec![Some("claude-opus-5-5".to_string()); 3]);

    let client = rig
        .st
        .integrations
        .temporal
        .as_ref()
        .unwrap()
        .client()
        .await
        .unwrap();
    let history = client
        .get_workflow_handle::<UntypedWorkflow>(format!("agent/{id}"))
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .to_json()
        .await
        .unwrap();
    // Only ids are in the history: nothing that was said.
    assert!(!String::from_utf8_lossy(&history).contains("pull request"));
    if std::env::var_os("RECORD").is_some() {
        std::fs::write(FIXTURE, &history).unwrap();
    }
    replay(&history).await;
}

async fn replay(history: &[u8]) {
    let options = WorkflowReplayerOptions::new()
        .register_workflow::<AgentRun>()
        .unwrap()
        .build();
    WorkflowReplayer::new(options)
        .unwrap()
        .replay_workflow(temporalio_client::WorkflowHistory::from_json(history).unwrap())
        .await
        .unwrap_or_else(|e| panic!("a recorded run no longer replays: {e}"));
}

/// A run recorded earlier and kept (`RECORD=1` records it again, after an intended change).
#[tokio::test]
async fn the_recorded_run_replays() {
    replay(&std::fs::read(FIXTURE).unwrap()).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn rejections_refusals_and_cancelling_end_cleanly(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    // An overloaded API is asked again; a rejection is told to the model; a refusal ends it.
    model.overloaded();
    model.then(
        "tool_use",
        json!([link("toolu_1", "ENG-1", 1, Some("Hi."))]),
    );
    model.then("refusal", json!([]));
    let id = ask(&rig, "Comment on pull request 1.").await;
    let approval = pending(&rig).await;
    decide(&rig, &approval, false).await;
    eventually!("the run fails", run(&rig, &id).await["status"] == "failed");
    assert_eq!(
        run(&rig, &id).await["problem"],
        "the model declined this request"
    );
    let requests = model.requests();
    assert_eq!(requests.len(), 3);
    let result = &requests[2].1["messages"][2]["content"][0];
    assert_eq!(result["is_error"], true);
    assert_eq!(result["content"], "The person declined this action.");
    assert!(rig.fake.comments(REPO, 1).is_empty());
    assert!(rig.links(1).await.is_empty());

    // Stopped while waiting: the approval is void and nothing happens.
    model.then(
        "tool_use",
        json!([link("toolu_2", "ENG-2", 2, Some("Later."))]),
    );
    let id = ask(&rig, "Comment on pull request 2.").await;
    let approval = pending(&rig).await;
    let path = format!("/workspaces/{}/ai/runs/{id}/cancel", rig.ws);
    rig.call(Method::POST, &path, J::Null).await;
    assert_eq!(run(&rig, &id).await["status"], "cancelled");
    let void: String = sqlx::query_scalar("SELECT status FROM ai_approvals WHERE id = $1::uuid")
        .bind(approval["id"].as_str().unwrap())
        .fetch_one(&rig.st.pg)
        .await
        .unwrap();
    assert_eq!(void, "void");
    assert!(rig.fake.comments(REPO, 2).is_empty());
    assert_eq!(model.requests().len(), 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_worker_killed_while_waiting_finishes_after_the_approval(pool: PgPool) {
    let model = Model::default();
    let mut rig = setup(pool, &model).await;
    model.then(
        "tool_use",
        json!([link("toolu_1", "ENG-1", 1, Some("Once."))]),
    );
    model.then("end_turn", json!([{ "type": "text", "text": "Done." }]));
    let id = ask(&rig, "Link and comment.").await;
    let approval = pending(&rig).await;
    rig.kill_worker();
    // The crash between the comment and its record: GitHub keeps it, the answer is lost.
    rig.fake.drop_next_comment_answer();
    decide(&rig, &approval, true).await;
    rig.start_worker();
    eventually!(
        "the run is done",
        run(&rig, &id).await["status"] == "done",
        900
    );
    assert_eq!(rig.fake.comments(REPO, 1).len(), 1);
    assert_eq!(rig.links(1).await, [GIT_OPEN]);
    assert_eq!(model.requests().len(), 2);
}

/// The workspace's limits, set by its admin.
async fn limit(rig: &Rig, limits: J) {
    let path = format!("/workspaces/{}/ai/settings", rig.ws);
    let body = json!({ "enabled": true, "confirm_writes": false, "limits": limits });
    rig.call(Method::PUT, &path, body).await;
}

async fn sql(rig: &Rig, statement: &'static str) {
    sqlx::query(statement).execute(&rig.st.pg).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_stops_at_a_limit_and_says_which(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    let read = |id: &str| json!([use_tool(id, "get_issue", json!({ "issue": "ENG-1" }))]);
    let stopped = async |prompt: &str, by: &str, words: &str| {
        let id = ask(&rig, prompt).await;
        eventually!("the run stops", run(&rig, &id).await["status"] == "failed");
        let stopped = run(&rig, &id).await;
        assert_eq!(stopped["stopped_by"], by, "{stopped}");
        assert!(
            stopped["problem"].as_str().unwrap().contains(words),
            "{stopped}"
        );
        stopped
    };

    // Money: 3,000 tokens of input on this model are 1.2 cents. The turn's call is still
    // made; the model is not asked again.
    limit(&rig, json!({ "run_cost_cents": 1 })).await;
    let dear = json!({ "input_tokens": 3_000, "output_tokens": 0 });
    model.then_using("tool_use", read("toolu_1"), dear);
    let money = stopped("Read ENG-1.", "run_cost_cents", "limit of 1 credit").await;
    assert_eq!(money["cost_micro_usd"], 12_000, "{money}");
    assert_eq!(money["limits"]["run_cost_cents"], 1);
    assert_eq!(money["limits"]["run_cost_credits"], 1);
    // 1.2 credits: a started credit is a whole one, in the run, the list and the chat.
    assert_eq!(money["cost_credits"], 2, "{money}");
    let ai = format!("/workspaces/{}/ai", rig.ws);
    let shown = rig.call(Method::GET, &ai, J::Null).await;
    assert_eq!(shown["runs"][0]["cost_credits"], 2, "{shown}");
    let chats = rig.call(Method::GET, &format!("{ai}/chats"), J::Null).await;
    let chat = chats["chats"][0]["id"].as_str().unwrap();
    let chat_path = format!("{ai}/chats/{chat}");
    // Words kept in money by an earlier version are not shown as money.
    sql(
        &rig,
        "UPDATE ai_runs SET problem = 'the run reached its money limit of $0.01'",
    )
    .await;
    let chat = rig.call(Method::GET, &chat_path, J::Null).await;
    let turn = &chat["turns"][0];
    assert_eq!(turn["cost_credits"], 2, "{chat}");
    assert_eq!(turn["problem"], "the run reached its limit of 1 credit");
    assert_eq!(model.requests().len(), 1);

    // Turns, with the money limit back at its default.
    limit(&rig, json!({ "run_cost_cents": null, "run_turns": 1 })).await;
    model.then("tool_use", read("toolu_2"));
    stopped("Read ENG-1 again.", "run_turns", "limit of 1 model turns").await;

    // Tokens of one run: 120 in a turn.
    limit(&rig, json!({ "run_turns": null, "run_tokens": 100 })).await;
    model.then("tool_use", read("toolu_3"));
    stopped("And again.", "run_tokens", "limit of 100 tokens").await;

    // Tokens of the workspace in a day: the runs before used them.
    limit(&rig, json!({ "run_tokens": null, "day_tokens": 3_000 })).await;
    stopped("Once more.", "day_tokens", "in a day").await;
    assert_eq!(model.requests().len(), 3, "the last run never asked");
}

#[sqlx::test(migrations = "../../migrations")]
async fn waiting_for_a_person_costs_a_run_no_time(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    limit(&rig, json!({ "run_minutes": 2 })).await;
    let comment = |id: &str, pr: i64| json!([link(id, &format!("ENG-{pr}"), pr, Some("Late."))]);
    let done = json!([{ "type": "text", "text": "Done." }]);

    // An hour passes, all of it waiting for the approval: the run goes on.
    model.then("tool_use", comment("toolu_1", 1));
    model.then("end_turn", done.clone());
    let id = ask(&rig, "Comment on pull request 1.").await;
    let approval = pending(&rig).await;
    sql(
        &rig,
        "UPDATE ai_runs SET started_at = started_at - interval '1 hour'",
    )
    .await;
    sql(
        &rig,
        "UPDATE ai_approvals SET created_at = created_at - interval '1 hour'",
    )
    .await;
    decide(&rig, &approval, true).await;
    eventually!("the run is done", run(&rig, &id).await["status"] == "done");
    let finished = run(&rig, &id).await;
    assert!(
        finished["working_ms"].as_i64().unwrap() < 60_000,
        "{finished}"
    );
    assert_eq!(rig.fake.comments(REPO, 1).len(), 1);

    // An hour of work before the approval: nothing approved afterwards happens.
    model.then("tool_use", comment("toolu_2", 2));
    let id = ask(&rig, "Comment on pull request 2.").await;
    let approval = pending(&rig).await;
    sqlx::query("UPDATE ai_runs SET started_at = started_at - interval '1 hour' WHERE id = $1")
        .bind(id.parse::<uuid::Uuid>().unwrap())
        .execute(&rig.st.pg)
        .await
        .unwrap();
    decide(&rig, &approval, true).await;
    eventually!("the run stops", run(&rig, &id).await["status"] == "failed");
    let stopped = run(&rig, &id).await;
    assert_eq!(stopped["stopped_by"], "run_minutes", "{stopped}");
    assert!(rig.fake.comments(REPO, 2).is_empty());
    assert!(rig.links(2).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_model_request_ends_with_the_runs_time(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    limit(&rig, json!({ "run_minutes": 1 })).await;
    // A run a second and a half from its limit, taken by hand: no workflow.
    let id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_runs (id, workspace_id, created_by, prompt, model, status, started_at)
         SELECT $1, $2, account_id, 'p', 'm', 'running', now() - interval '58500 milliseconds'
         FROM workspace_members LIMIT 1",
    )
    .bind(id)
    .bind(rig.ws)
    .execute(&rig.st.pg)
    .await
    .unwrap();
    sqlx::query("INSERT INTO ai_messages (run_id, seq, role, content) VALUES ($1, 0, 'user', $2)")
        .bind(id)
        .bind(json!([{ "type": "text", "text": "p" }]))
        .execute(&rig.st.pg)
        .await
        .unwrap();
    model.slow(Duration::from_secs(30));
    let asked = std::time::Instant::now();
    let turn = server::ai::runs::model_turn(&rig.st, id).await.unwrap();
    assert_eq!(turn, server::integrations::contract::Turn::Over);
    assert!(asked.elapsed() < Duration::from_secs(10));
    let by: Option<String> = sqlx::query_scalar("SELECT stopped_by FROM ai_runs WHERE id = $1")
        .bind(id)
        .fetch_one(&rig.st.pg)
        .await
        .unwrap();
    assert_eq!(by.as_deref(), Some("run_minutes"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_follow_up_goes_on_with_the_chat(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    let first = json!([
        { "type": "thinking", "thinking": "Looking.", "signature": "sig-1" },
        { "type": "text", "text": "There are two issues." },
    ]);
    model.then("end_turn", first.clone());
    model.then("end_turn", json!([{ "type": "text", "text": "ENG-2." }]));
    let chat = ask(&rig, "How many issues are there?").await;
    eventually!(
        "the run is done",
        run(&rig, &chat).await["status"] == "done"
    );

    let path = format!("/workspaces/{}/ai/runs", rig.ws);
    let body = json!({ "prompt": "And the newest?", "chat": chat });
    let second = rig.call(Method::POST, &path, body).await;
    assert_eq!(second["chat"], chat.as_str());
    let id = second["id"].as_str().unwrap();
    eventually!("it answered", run(&rig, id).await["status"] == "done");

    // The model was given the whole chat, the earlier reply exactly as it came.
    let sent = &model.requests()[1].1["messages"];
    assert_eq!(sent.as_array().unwrap().len(), 3);
    assert_eq!(sent[1]["content"], first);
    assert_eq!(sent[2]["content"][0]["text"], "And the newest?");

    let path = format!("/workspaces/{}/ai/chats/{chat}", rig.ws);
    let shown = rig.call(Method::GET, &path, J::Null).await;
    assert_eq!(shown["turns"].as_array().unwrap().len(), 2);
    assert_eq!(shown["turns"][0]["blocks"][0]["type"], "thinking");
    assert_eq!(shown["turns"][1]["blocks"][0]["text"], "ENG-2.");
    let path = format!("/workspaces/{}/ai/chats", rig.ws);
    let listed = rig.call(Method::GET, &path, J::Null).await;
    assert_eq!(listed["chats"].as_array().unwrap().len(), 1);
    assert_eq!(listed["chats"][0]["title"], "How many issues are there?");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_trackers_tools_search_file_and_take_back(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    model.then(
        "tool_use",
        json!([use_tool(
            "toolu_1",
            "search_issues",
            json!({ "team": "ENG" })
        )]),
    );
    model.then(
        "tool_use",
        json!([use_tool(
            "toolu_2",
            "create_issue",
            json!({ "team": "ENG", "title": "Add a skill tree" })
        )]),
    );
    model.then(
        "tool_use",
        json!([use_tool(
            "toolu_3",
            "delete_issue",
            json!({ "issue": "ENG-1" })
        )]),
    );
    model.then("end_turn", json!([{ "type": "text", "text": "Done." }]));
    let id = ask(&rig, "File an issue for a skill tree.").await;

    // Reading and filing one issue go ahead; removing waits for a person.
    let approval = pending(&rig).await;
    assert_eq!(approval["tool"], "delete_issue");
    assert_eq!(approval["effect"], "destructive");
    // The chat shows the same approval, with all that a person is shown of it.
    let path = format!("/workspaces/{}/ai/chats/{id}", rig.ws);
    let shown = rig.call(Method::GET, &path, J::Null).await;
    let asked = &shown["turns"][0]["blocks"][2]["approval"];
    // (The name is of use only to someone else, who is not shown the chat.)
    for (field, value) in approval.as_object().unwrap() {
        if field != "requested_name" {
            assert_eq!(&asked[field], value, "{field}");
        }
    }
    decide(&rig, &approval, false).await;
    eventually!("the run is done", run(&rig, &id).await["status"] == "done");

    let shown = rig.call(Method::GET, &path, J::Null).await;
    let blocks = &shown["turns"][0]["blocks"];
    assert_eq!(blocks[0]["status"], "done", "{blocks}");
    assert_eq!(blocks[0]["result"]["total"], 2, "{blocks}");
    assert_eq!(blocks[1]["status"], "done", "{blocks}");
    assert_eq!(blocks[1]["can_undo"], true, "{blocks}");
    assert_eq!(blocks[2]["status"], "rejected", "{blocks}");
    // No key made for a call is left.
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM api_tokens WHERE kind = 'run'")
        .fetch_one(&rig.st.pg)
        .await
        .unwrap();
    assert_eq!(keys, 0);

    let call = blocks[1]["call"].as_str().unwrap();
    let path = format!("/workspaces/{}/ai/calls/{call}/undo", rig.ws);
    rig.call(Method::POST, &path, J::Null).await;
    let found = rig
        .call(
            Method::GET,
            &format!("/api/v1/issues?workspace={}&q=skill", rig.ws),
            J::Null,
        )
        .await;
    assert_eq!(found["total"], 0, "{found}");
}

/// The team triages, and `issue` waits in the queue.
async fn in_triage(rig: &Rig, issue: uuid::Uuid) {
    let team = rig.team;
    let rule = TeamTriage {
        id: team_triage_id(team),
        team_id: team,
        enabled: true,
        require_priority: false,
    };
    let mark = IssueTriage {
        id: issue_triage_id(issue),
        team_id: team,
        issue_id: issue,
        snoozed_until: None,
    };
    let me: uuid::Uuid = sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
        .bind("ada@example.test")
        .fetch_one(&rig.st.pg)
        .await
        .unwrap();
    let system = sync_server::testkit::system_ctx(rig.ws, me);
    let ops = vec![
        protocol::Op::Insert {
            model: ModelKind::TeamTriage,
            id: rule.id,
            fields: rule.to_fields(),
        },
        protocol::Op::Insert {
            model: ModelKind::IssueTriage,
            id: mark.id,
            fields: mark.to_fields(),
        },
    ];
    let tx = sync_server::transaction(ops);
    rig.st.engine.mutate(&system, tx).await.unwrap();
}

/// How often the status of `issue` was changed.
async fn moves(rig: &Rig, issue: uuid::Uuid) -> usize {
    let rows = rig.rows(ModelKind::IssueHistory, "issue_id", issue).await;
    rows.iter().filter(|r| r.str("field") == "state_id").count()
}

/// What a run asked for and a person approved is carried out by the worker, once, even where
/// only a person may decide (an issue in triage).
#[sqlx::test(migrations = "../../migrations")]
async fn what_a_person_approves_is_done_once(pool: PgPool) {
    let model = Model::default();
    let rig = setup(pool, &model).await;
    let settings = format!("/workspaces/{}/ai/settings", rig.ws);
    let ask_first = json!({ "enabled": true, "confirm_writes": true });
    rig.call(Method::PUT, &settings, ask_first).await;
    let issue = rig.issues[0];
    in_triage(&rig, issue).await;
    let done_state = json!({ "issue": "ENG-1", "state": "Done" });
    model.then(
        "tool_use",
        json!([use_tool("toolu_1", "move_state", done_state)]),
    );
    model.then(
        "end_turn",
        json!([{ "type": "text", "text": "Closed it." }]),
    );

    let id = ask(&rig, "Close ENG-1.").await;
    let approval = pending(&rig).await;
    eventually!(
        "the run shows as waiting",
        run(&rig, &id).await["status"] == "waiting"
    );
    assert_eq!(moves(&rig, issue).await, 0);

    decide(&rig, &approval, true).await;
    let path = format!(
        "{}/workspaces/{}/ai/approvals/{}",
        rig.base,
        rig.ws,
        approval["id"].as_str().unwrap()
    );
    let again = rig
        .http
        .post(path)
        .bearer_auth(&rig.owner)
        .json(&json!({ "approve": true }))
        .send()
        .await
        .unwrap();
    assert!(!again.status().is_success(), "{}", again.status());
    eventually!("the run is done", run(&rig, &id).await["status"] == "done");
    let calls: Vec<String> = sqlx::query_scalar("SELECT status FROM ai_tool_calls")
        .fetch_all(&rig.st.pg)
        .await
        .unwrap();
    assert_eq!(calls, ["done"]);
    assert_eq!(moves(&rig, issue).await, 1);
}
