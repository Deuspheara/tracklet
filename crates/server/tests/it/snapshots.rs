//! The ten-minute snapshots: written when a workspace changed, and not otherwise. Skips when the
//! object store is down.
use crate::attachments::start_with;
use serde_json::json;
use server::snapshots::compact;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn an_unchanged_workspace_is_not_written_again(pool: PgPool) {
    let Some(srv) = start_with(pool.clone(), |_| {}).await else {
        return;
    };
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-snap", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let noted = |group: Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Option<i64>>(
                "SELECT MAX(sync_id) FROM snapshots WHERE group_id = $1",
            )
            .bind(group)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };

    compact(&srv.st, ws_id).await.unwrap();
    let first = noted(team).await.expect("the team was written");
    // Forget one group's file: an unchanged workspace is left alone, so it stays forgotten.
    sqlx::query("DELETE FROM snapshots WHERE group_id = $1")
        .bind(team)
        .execute(&pool)
        .await
        .unwrap();
    compact(&srv.st, ws_id).await.unwrap();
    assert_eq!(noted(team).await, None);

    // All of them forgotten, as after a restore: written again.
    sqlx::query("DELETE FROM snapshots")
        .execute(&pool)
        .await
        .unwrap();
    compact(&srv.st, ws_id).await.unwrap();
    assert_eq!(noted(team).await, Some(first));

    let (s, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "A change"}),
        )
        .await;
    assert_eq!(s, 200, "{issue}");
    compact(&srv.st, ws_id).await.unwrap();
    assert!(noted(team).await > Some(first));
}
