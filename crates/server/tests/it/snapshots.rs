//! The ten-minute snapshots: written when a workspace changed, and not otherwise. Skips when the
//! object store is down.
use crate::attachments::{Srv, start_with};
use serde_json::json;
use server::snapshots::{compact, prune_listed, prune_snapshots, snapshot_files};
use sqlx::PgPool;
use std::time::Duration;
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

/// A file a newer one replaced holds what was since deleted or erased: it must not stay.
#[sqlx::test(migrations = "../../migrations")]
async fn a_replaced_snapshot_file_does_not_stay(pool: PgPool) {
    let Some(srv) = start_with(pool.clone(), |_| {}).await else {
        return;
    };
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-prune", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let newest = || {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT object_key FROM snapshots WHERE group_id = $1 ORDER BY sync_id DESC LIMIT 1",
            )
            .bind(team)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let blobs = srv.st.blobs.clone().unwrap();
    let there = |key: String| {
        let (blobs, http) = (blobs.clone(), srv.http.clone());
        async move {
            let url = blobs.presign(&key).await.unwrap();
            http.get(url).send().await.unwrap().status().is_success()
        }
    };

    compact(&srv.st, ws_id).await.unwrap();
    let first = newest().await;
    let (s, issue) = srv
        .post(
            "/api/v1/issues",
            Some(&alice),
            json!({"workspace": ws_id, "team": "ENG", "title": "A change"}),
        )
        .await;
    assert_eq!(s, 200, "{issue}");
    compact(&srv.st, ws_id).await.unwrap();
    let second = newest().await;
    assert_ne!(first, second);
    // Just replaced: a client may still hold its address.
    assert!(there(first.clone()).await);
    // A group that is no more.
    let gone = format!("snapshots/{ws_id}/{}/1.bin", Uuid::now_v7());
    blobs.put(&gone, vec![1]).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;

    let hour = Duration::from_secs(3600);
    assert_eq!(
        prune_snapshots(&srv.st, ws_id, hour, true).await.unwrap(),
        0
    );
    let counted = prune_snapshots(&srv.st, ws_id, Duration::ZERO, false)
        .await
        .unwrap();
    assert!(counted >= 2, "{counted}");
    assert!(there(first.clone()).await && there(gone.clone()).await);

    let deleted = prune_snapshots(&srv.st, ws_id, Duration::ZERO, true)
        .await
        .unwrap();
    assert_eq!(deleted, counted);
    assert!(!there(first).await && !there(gone).await);
    assert!(there(second).await);
    assert_eq!(
        prune_snapshots(&srv.st, ws_id, Duration::ZERO, true)
            .await
            .unwrap(),
        0
    );
}

/// A workspace written twice, with a change between: the server, its id, its team's, and the
/// two files of the team.
async fn written_twice(pool: &PgPool) -> Option<(Srv, Uuid, Uuid, [String; 2], String)> {
    let srv = start_with(pool.clone(), |_| {}).await?;
    let (alice, _) = srv.login("alice@example.com").await;
    let (s, ws) = srv
        .post(
            "/workspaces",
            Some(&alice),
            json!({"name": "Acme", "slug": "acme-runs", "team_name": "Engineering", "team_key": "ENG"}),
        )
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    compact(&srv.st, ws_id).await.unwrap();
    let first = noted_key(pool, team).await;
    change(&srv, &alice, ws_id).await;
    compact(&srv.st, ws_id).await.unwrap();
    let second = noted_key(pool, team).await;
    assert_ne!(first, second);
    Some((srv, ws_id, team, [first, second], alice))
}

async fn change(srv: &Srv, token: &str, ws: Uuid) {
    let body = json!({"workspace": ws, "team": "ENG", "title": "A change"});
    let (s, issue) = srv.post("/api/v1/issues", Some(token), body).await;
    assert_eq!(s, 200, "{issue}");
}

async fn noted_key(pool: &PgPool, group: Uuid) -> String {
    sqlx::query_scalar(
        "SELECT object_key FROM snapshots WHERE group_id = $1 ORDER BY sync_id DESC LIMIT 1",
    )
    .bind(group)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// The keys of the files of one group.
async fn files_of(srv: &Srv, ws: Uuid, group: Uuid) -> Vec<String> {
    let prefix = format!("snapshots/{ws}/{group}/");
    let mut keys: Vec<String> = snapshot_files(&srv.st, ws)
        .await
        .unwrap()
        .into_iter()
        .map(|f| f.location.to_string())
        .filter(|k| k.starts_with(&prefix))
        .collect();
    keys.sort();
    keys
}

/// After a restore nothing is noted until the next write: nothing says which file is current.
#[sqlx::test(migrations = "../../migrations")]
async fn a_live_group_with_no_noted_file_keeps_all_its_files(pool: PgPool) {
    let Some((srv, ws, team, written, _)) = written_twice(&pool).await else {
        return;
    };
    sqlx::query("DELETE FROM snapshots WHERE group_id = $1")
        .bind(team)
        .execute(&pool)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    prune_snapshots(&srv.st, ws, Duration::ZERO, true)
        .await
        .unwrap();
    let mut written = written.to_vec();
    written.sort();
    assert_eq!(files_of(&srv, ws, team).await, written);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_file_written_after_the_listing_stays_like_the_one_before_it(pool: PgPool) {
    let Some((srv, ws, team, [_, second], alice)) = written_twice(&pool).await else {
        return;
    };
    let listed = snapshot_files(&srv.st, ws).await.unwrap();
    change(&srv, &alice, ws).await;
    compact(&srv.st, ws).await.unwrap();
    let third = noted_key(&pool, team).await;
    assert_ne!(second, third);
    tokio::time::sleep(Duration::from_secs(1)).await;
    prune_listed(&srv.st, ws, listed, Duration::ZERO, true)
        .await
        .unwrap();
    // The second was current when listed, and may just have been handed out.
    let mut stay = vec![second, third];
    stay.sort();
    assert_eq!(files_of(&srv, ws, team).await, stay);
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_runs_on_one_workspace_delete_what_was_counted_once(pool: PgPool) {
    let Some((srv, ws, team, [_, second], _)) = written_twice(&pool).await else {
        return;
    };
    tokio::time::sleep(Duration::from_secs(1)).await;
    let all = async || snapshot_files(&srv.st, ws).await.unwrap().len();
    let before = all().await;
    let run = async |delete| {
        prune_snapshots(&srv.st, ws, Duration::ZERO, delete)
            .await
            .unwrap()
    };
    let counted = run(false).await;
    assert!(counted > 0);
    // Both at once: neither fails on what the other took.
    let (one, other) = tokio::join!(run(true), run(true));
    assert!(
        one == counted || other == counted,
        "{one} {other} {counted}"
    );
    assert_eq!(before - all().await, counted);
    assert_eq!(files_of(&srv, ws, team).await, vec![second]);
    assert_eq!(run(true).await, 0);
}

/// The noted file stays even when a later file, never noted, follows it in the store.
#[sqlx::test(migrations = "../../migrations")]
async fn the_noted_file_stays_behind_a_later_unnoted_one(pool: PgPool) {
    let Some((srv, ws, team, [_, current], _)) = written_twice(&pool).await else {
        return;
    };
    let blobs = srv.st.blobs.clone().unwrap();
    blobs
        .put(&format!("snapshots/{ws}/{team}/0.bin"), vec![1])
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    prune_snapshots(&srv.st, ws, Duration::ZERO, true)
        .await
        .unwrap();
    assert!(files_of(&srv, ws, team).await.contains(&current));
}

/// The grace counts from the replacement, not from when the replaced file was written.
#[sqlx::test(migrations = "../../migrations")]
async fn an_old_file_replaced_just_now_stays(pool: PgPool) {
    let Some((srv, ws, team, [_, second], alice)) = written_twice(&pool).await else {
        return;
    };
    tokio::time::sleep(Duration::from_secs(3)).await;
    change(&srv, &alice, ws).await;
    server::snapshots::write_snapshots(&srv.st, ws)
        .await
        .unwrap();
    prune_snapshots(&srv.st, ws, Duration::from_secs(2), true)
        .await
        .unwrap();
    assert!(files_of(&srv, ws, team).await.contains(&second));
}

/// The address of the database of this test.
fn url_of(pool: &PgPool) -> String {
    let url = std::env::var("DATABASE_URL").unwrap();
    let (server, _) = url.rsplit_once('/').unwrap();
    format!(
        "{server}/{}",
        pool.connect_options().get_database().unwrap()
    )
}

/// The command as the operator runs it, against the database of this test.
async fn count_command(pool: &PgPool) -> std::process::Output {
    let var = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    std::process::Command::new(env!("CARGO_BIN_EXE_server"))
        .env_clear()
        .env("DATABASE_URL", url_of(pool))
        .env("PUBLIC_URL", "https://tracklet.example.test")
        .env("S3_ENDPOINT", var("S3_ENDPOINT", "http://localhost:9000"))
        .env("S3_ACCESS_KEY", var("S3_ACCESS_KEY", "minioadmin"))
        .env("S3_SECRET_KEY", var("S3_SECRET_KEY", "minioadmin"))
        .env("S3_BUCKET", var("S3_BUCKET", "tracklet"))
        .arg("--count-old-snapshots")
        .output()
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn counting_old_snapshots_migrates_nothing(pool: PgPool) {
    let out = count_command(&pool).await;
    let tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tables, 0);
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("no snapshot tables"), "{said}");
}

/// An up to date database is counted; one with a migration still to apply keeps it so.
#[sqlx::test(migrations = "../../migrations")]
async fn counting_old_snapshots_leaves_pending_migrations(pool: PgPool) {
    let last = "DELETE FROM _sqlx_migrations WHERE version = \
                (SELECT max(version) FROM _sqlx_migrations)";
    sqlx::query(last).execute(&pool).await.unwrap();
    let applied = "SELECT count(*) FROM _sqlx_migrations";
    let before: i64 = sqlx::query_scalar(applied).fetch_one(&pool).await.unwrap();
    let out = count_command(&pool).await;
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(
        said.contains("0 snapshot files are no longer used"),
        "{said}"
    );
    let after: i64 = sqlx::query_scalar(applied).fetch_one(&pool).await.unwrap();
    assert_eq!(after, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_counting_connections_refuse_to_write(pool: PgPool) {
    let pg = server::snapshots::read_only(&url_of(&pool)).await.unwrap();
    let refused = sqlx::query("DELETE FROM snapshots").execute(&pg).await;
    let said = refused.unwrap_err().to_string();
    assert!(said.contains("read-only"), "{said}");
}
