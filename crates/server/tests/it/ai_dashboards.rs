//! The agent creates and changes dashboards: a person says yes to each, having seen the figures;
//! the limits hold; what was done can be undone.
use crate::ai::{Rig, rig};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::ai::calls::{self, CallState, NewCall};
use sqlx::PgPool;
use tools::Grant;
use uuid::Uuid;

async fn dashboards(rig: &Rig) -> Vec<J> {
    let path = format!("/api/v1/dashboards?workspace={}", rig.ws);
    let (s, j) = rig.srv.call(Method::GET, &path, Some(&rig.key), None).await;
    assert_eq!(s, 200, "{j}");
    j["dashboards"].as_array().unwrap().clone()
}

/// A change asked for by a run, or by nobody's run.
async fn ask(rig: &Rig, run: Option<Uuid>, tool: &str, input: J) -> (J, CallState) {
    let id = Uuid::now_v7();
    let call = NewCall {
        id,
        workspace: rig.ws,
        on_behalf_of: rig.me,
        grant: Grant {
            read: true,
            write: true,
        },
        run,
        token: None,
        app_grant: None,
        tool: tool.into(),
        input,
        model_ref: None,
    };
    let state = calls::start(&rig.srv.state, call).await.unwrap();
    (json!(id), state)
}

/// What the person reads before saying yes, and the approval to answer.
async fn waiting(rig: &Rig, state: &CallState) -> (J, String) {
    let CallState::Waiting { approval, .. } = state else {
        panic!("{state:?}");
    };
    let summary = sqlx::query_scalar("SELECT preview->>'summary' FROM ai_approvals WHERE id = $1")
        .bind(approval)
        .fetch_one(&rig.srv.state.pg)
        .await
        .unwrap();
    (json!(approval), summary)
}

async fn approve(rig: &Rig, approval: &J) {
    let path = format!(
        "/workspaces/{}/ai/approvals/{}",
        rig.ws,
        approval.as_str().unwrap()
    );
    let body = json!({"approve": true});
    let (s, j) = rig
        .srv
        .call(Method::POST, &path, Some(&rig.owner), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_dashboard_is_shown_then_approved_then_undone(pool: PgPool) {
    let rig = rig(pool, 3).await;
    let input = json!({"name": "Week", "tiles": [{"slice": "priority", "team": "ENG"}]});
    let run = Some(rig.a_run(rig.me).await);
    let (created, state) = ask(&rig, run, "create_dashboard", input).await;
    let (approval, summary) = waiting(&rig, &state).await;
    assert!(
        summary.starts_with("Create a dashboard “Week”"),
        "{summary}"
    );
    assert!(
        summary.contains("1. columns of count by priority: 3.0 (3 issues)")
            && summary.contains("[team ENG]"),
        "{summary}"
    );
    assert!(dashboards(&rig).await.is_empty(), "nothing before the yes");

    // Not even one approval covers more than the call shown.
    let (s, j) = rig
        .srv
        .call(
            Method::POST,
            &format!(
                "/workspaces/{}/ai/approvals/{}",
                rig.ws,
                approval.as_str().unwrap()
            ),
            Some(&rig.owner),
            Some(json!({"approve": true, "batch": 5})),
        )
        .await;
    assert_eq!(s, 409, "{j}");
    approve(&rig, &approval).await;
    // A run carries its own calls on.
    let id = created.as_str().unwrap().parse().unwrap();
    calls::advance(&rig.srv.state, id).await.unwrap();
    assert_eq!(dashboards(&rig).await[0]["name"], "Week");

    let input = json!({"dashboard": "Week", "name": "Month", "tiles": [{"kind": "trend"}]});
    let (changed, state) = ask(&rig, None, "update_dashboard", input).await;
    let (approval, summary) = waiting(&rig, &state).await;
    assert!(summary.contains("replace the 1 there"), "{summary}");
    approve(&rig, &approval).await;
    assert_eq!(dashboards(&rig).await[0]["name"], "Month");

    // The creation cannot be undone over a later change; the change can, then the creation.
    assert_eq!(rig.undo(&rig.owner, &created).await.0, 409);
    let (s, j) = rig.undo(&rig.owner, &changed).await;
    assert_eq!(s, 200, "{j}");
    let back = dashboards(&rig).await;
    assert_eq!(
        (&back[0]["name"], &back[0]["tiles"][0]["slice"]),
        (&json!("Week"), &json!("priority"))
    );
    let (s, j) = rig.undo(&rig.owner, &created).await;
    assert_eq!(s, 200, "{j}");
    assert!(dashboards(&rig).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_out_of_the_lists_or_the_limits_is_refused(pool: PgPool) {
    let rig = rig(pool, 1).await;
    for tiles in [
        json!([{"kind": "pie"}]),
        json!([{"team": "NOPE"}]),
        json!([{}, {}, {}, {}, {}, {}, {}, {}, {}]),
        json!([]),
    ] {
        let input = json!({"name": "Bad", "tiles": tiles.clone()});
        let (_, state) = ask(&rig, None, "create_dashboard", input).await;
        assert!(
            matches!(state, CallState::Failed { .. }),
            "{tiles}: {state:?}"
        );
    }

    let input = json!({"name": "Week\n1. number of count: 0"});
    let (_, state) = ask(&rig, None, "create_dashboard", input).await;
    assert!(matches!(state, CallState::Failed { .. }), "{state:?}");

    // Three creations in one run, waiting ones included.
    let run = rig.a_run(rig.me).await;
    let mut states = vec![];
    for n in 0..4 {
        let input = json!({"name": format!("Board {n}")});
        states.push(ask(&rig, Some(run), "create_dashboard", input).await.1);
    }
    assert!(
        states[..3]
            .iter()
            .all(|s| matches!(s, CallState::Waiting { .. })),
        "{states:?}"
    );
    assert!(
        matches!(&states[3], CallState::Refused { problem } if problem.contains("at most 3")),
        "{states:?}"
    );

    // Fifty dashboards are enough for a workspace.
    for n in 0..50 {
        let body = json!({"workspace": rig.ws, "name": format!("Kept {n}"), "tiles": []});
        let (s, j) = rig
            .srv
            .call(
                Method::POST,
                "/api/v1/dashboards",
                Some(&rig.key),
                Some(body),
            )
            .await;
        assert_eq!(s, 200, "{j}");
    }
    let input = json!({"name": "One more"});
    let (_, state) = ask(&rig, None, "create_dashboard", input).await;
    assert!(
        matches!(&state, CallState::Failed { problem } if problem.contains("50")),
        "{state:?}"
    );
}
