//! The hosts a workspace trusts: what agents may write unasked, and what a chat makes a link.
use crate::ai_rig::rig;

use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_names_the_domains_it_trusts(pool: PgPool) {
    let rig = rig(pool, 2).await;
    let on = json!({"enabled": true, "confirm_writes": false, "link_without_approval": true});
    assert_eq!(rig.put_settings(&rig.owner, on).await.0, 200);
    let link = |n: i64| {
        let comment = format!("See https://docs.acme.example/{n}");
        json!({"issue": format!("ENG-{n}"), "pull_request": format!("acme/app#{n}"),
            "comment": comment})
    };
    let asked = rig.call(&rig.key, "link_pr_to_issue", link(1)).await;
    assert_eq!(asked["status"], "waiting", "{asked}");

    let named = json!({"enabled": true, "confirm_writes": false,
        "allowed_domains": [" Docs.Acme.example ", "docs.acme.example"]});
    let (s, j) = rig.put_settings(&rig.owner, named).await;
    assert_eq!(s, 200, "{j}");
    // A change that does not name the list keeps it.
    rig.rule("github_teams").await;
    assert_eq!(
        rig.overview(&rig.owner).await["settings"]["allowed_domains"],
        json!(["docs.acme.example"])
    );
    let done = rig.call(&rig.key, "link_pr_to_issue", link(2)).await;
    assert_eq!(done["status"], "done", "{done}");

    for bad in [
        "https://a.example",
        "*.acme.example",
        "localhost",
        "a.example/x",
        "me@a.example",
    ] {
        let change = json!({"enabled": true, "confirm_writes": false, "allowed_domains": [bad]});
        let (s, j) = rig.put_settings(&rig.owner, change).await;
        assert_eq!(s, 400, "{bad}: {j}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reply_keeps_its_links_only_to_known_hosts(pool: PgPool) {
    let rig = rig(pool, 1).await;
    let run = rig.a_run(rig.me).await;
    let known = "See [the change](https://github.com/acme/app/pull/1).";
    let unknown = "See [the page](https://elsewhere.test/a).";
    let said = json!([{"type": "text", "text": known}, {"type": "text", "text": unknown}]);
    sqlx::query(
        "INSERT INTO ai_messages (run_id, seq, role, content) VALUES ($1, 1, 'assistant', $2)",
    )
    .bind(run)
    .bind(&said)
    .execute(&rig.srv.state.pg)
    .await
    .unwrap();
    sqlx::query("UPDATE ai_runs SET live = $2 WHERE id = $1")
        .bind(run)
        .bind(json!([{"type": "thinking", "thinking": unknown}]))
        .execute(&rig.srv.state.pg)
        .await
        .unwrap();
    let get = async |path: String| {
        let path = format!("/workspaces/{}/ai/{path}", rig.ws);
        let (s, j) = rig
            .srv
            .call(Method::GET, &path, Some(&rig.owner), None)
            .await;
        assert_eq!(s, 200, "{j}");
        j
    };
    let written = format!("```text\n{unknown}\n```");
    let turn = get(format!("chats/{run}")).await["turns"][0].clone();
    assert_eq!(turn["blocks"][0]["text"], known, "{turn}");
    assert_eq!(turn["blocks"][1]["text"], written, "{turn}");
    assert_eq!(turn["live"][0]["text"], written, "{turn}");
    let page = get(format!("runs/{run}")).await;
    assert_eq!(page["said"][2]["text"], written, "{page}");

    // Trusted by the workspace, it is a link again; what is stored never changed.
    let named = json!({"enabled": true, "confirm_writes": false,
        "allowed_domains": ["elsewhere.test"]});
    assert_eq!(rig.put_settings(&rig.owner, named).await.0, 200);
    let turn = get(format!("chats/{run}")).await["turns"][0].clone();
    assert_eq!(turn["blocks"][1]["text"], unknown, "{turn}");
}
