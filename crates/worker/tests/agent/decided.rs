//! A call a person approved: the worker carries it out, once.
use super::*;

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
