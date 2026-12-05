//! The whole connection: a real worker process, a real Temporal (`just up`; `TEMPORAL_ADDRESS`),
//! the server and a stand-in GitHub.
#[macro_use]
mod common;

use common::*;
use connectors::fake::Pull;
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::time::Duration;
use temporalio_client::{UntypedWorkflow, WorkflowDescribeOptions, WorkflowFetchHistoryOptions};
use temporalio_sdk::workflow_replayer::{WorkflowReplayer, WorkflowReplayerOptions};
use worker::workflows::sync::ConnectionSync;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/connection_sync.json"
);

#[sqlx::test(migrations = "../../migrations")]
async fn a_pull_request_reaches_its_issue_and_follows_it(pool: PgPool) {
    let rig = rig(pool, 43_200, 2).await;
    let installation = rig.fake.install("ada", "acme", &[REPO]);
    let mut pull = Pull::open(1, "ENG-1 add sign-in", "ada/eng-1");
    pull.updated = ago(60);
    rig.fake.put_pull(REPO, pull.clone());
    rig.finish_connect(installation).await;

    eventually!(
        "the open pull request is linked",
        rig.links(1).await == [GIT_OPEN]
    );
    assert_eq!(rig.status_kind(1).await, STATE_STARTED);
    let early = rig.fake.pull_delivery(installation, REPO, 1, "opened");

    // Merged, and GitHub says so.
    pull.merged = true;
    pull.title = "Closes ENG-1".into();
    pull.body = "Fixes ENG-1".into();
    pull.updated = ago(0);
    rig.fake.put_pull(REPO, pull);
    let merged = rig.fake.pull_delivery(installation, REPO, 1, "closed");
    let (s, j) = rig.deliver(&merged).await;
    assert_eq!(s, 202, "{j}");
    eventually!("the merge is applied", rig.links(1).await == [GIT_MERGED]);
    eventually!("the issue is done", rig.status_kind(1).await == STATE_DONE);

    // Delivered again, and an older one arriving late: nothing moves.
    let (_, j) = rig.deliver(&merged).await;
    assert_eq!(j["duplicate"], true, "{j}");
    let (s, _) = rig.deliver(&early).await;
    assert_eq!(s, 202);
    eventually!("the late delivery was read", {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM connector_events WHERE applied_at IS NULL",
        )
        .fetch_one(&rig.st.pg)
        .await
        .unwrap()
            == 0
    });
    assert_eq!(rig.links(1).await, [GIT_MERGED]);
    assert_eq!(rig.history_events(1, "linked").await, 1);
    assert_eq!(rig.history_events(1, "merged").await, 1);
    assert_eq!(rig.links(2).await, [] as [i64; 0]);

    let c = rig.connection().await;
    assert_eq!(
        (&c["health"], &c["revoked"]),
        (&json!("healthy"), &json!(false)),
        "{c}"
    );
    assert_eq!(c["problem"], J::Null);

    // The history of the run replays with the code that made it.
    let id = format!("sync/{}", c["id"].as_str().unwrap());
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
        .get_workflow_handle::<UntypedWorkflow>(&id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .to_json()
        .await
        .unwrap();
    if std::env::var_os("RECORD").is_some() {
        std::fs::create_dir_all(std::path::Path::new(FIXTURE).parent().unwrap()).unwrap();
        std::fs::write(FIXTURE, &history).unwrap();
    }
    replay(&history).await;
}

async fn replay(history: &[u8]) {
    let options = WorkflowReplayerOptions::new()
        .register_workflow::<ConnectionSync>()
        .unwrap()
        .build();
    WorkflowReplayer::new(options)
        .unwrap()
        .replay_workflow(temporalio_client::WorkflowHistory::from_json(history).unwrap())
        .await
        .unwrap_or_else(|e| panic!("a recorded run no longer replays: {e}"));
}

/// A run recorded earlier and kept: a change that breaks running workflows fails here. After an
/// intended change (behind a patch, or a new workflow type), record it again with `RECORD=1`.
#[tokio::test]
async fn the_recorded_history_replays() {
    replay(&std::fs::read(FIXTURE).unwrap()).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_delivery_is_found_and_marks_the_webhooks_failing(pool: PgPool) {
    let rig = rig(pool, 43_200, 2).await;
    let installation = rig.fake.install("ada", "acme", &[REPO]);
    let mut earlier = Pull::open(9, "unrelated", "x");
    earlier.updated = ago(3600);
    rig.fake.put_pull(REPO, earlier);
    rig.finish_connect(installation).await;
    let before = rig.synced().await;
    assert_eq!(before["health"], "unproven");

    // Ten minutes ago, and no delivery ever said so.
    let mut lost = Pull::open(2, "ENG-2 fix", "eng-2");
    lost.updated = ago(600);
    rig.fake.put_pull(REPO, lost);
    let path = format!(
        "/workspaces/{}/integrations/github/{}/sync",
        rig.ws,
        before["id"].as_str().unwrap()
    );
    rig.call(Method::POST, &path, J::Null).await;
    eventually!("reconciliation finds it", rig.links(2).await == [GIT_OPEN]);
    eventually!(
        "the webhooks count as failing",
        rig.connection().await["health"] == "failing"
    );
    let c = rig.connection().await;
    let wait = c["next_sync_at"].as_i64().unwrap() - c["synced_at"].as_i64().unwrap();
    assert!((13 * 60_000..=17 * 60_000).contains(&wait), "{wait} ms");
}

// The timer's cases, each on a rig of its own so they run side by side. Every wait is capped at
// five seconds (the shortest floor).
#[sqlx::test(migrations = "../../migrations")]
async fn the_timer_reconciles_and_survives_limits_and_failures(pool: PgPool) {
    let rig = rig(pool, 5, 3).await;
    rig.connect().await;
    rig.synced().await;

    // Nobody says anything: the timer finds it.
    rig.fake.put_pull(REPO, Pull::open(1, "ENG-1", "a"));
    eventually!("the timer finds it", rig.links(1).await == [GIT_OPEN]);

    rig.fake.limit(3, 1);
    rig.fake.put_pull(REPO, Pull::open(2, "ENG-2", "b"));
    eventually!("after a rate limit", rig.links(2).await == [GIT_OPEN]);

    rig.fake.fail(2);
    rig.fake.put_pull(REPO, Pull::open(3, "ENG-3", "c"));
    eventually!("after server errors", rig.links(3).await == [GIT_OPEN]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_timer_reads_nothing_while_suspended(pool: PgPool) {
    let rig = rig(pool, 5, 1).await;
    let installation = rig.connect().await;
    rig.synced().await;

    // Suspended: nothing is read until it is back.
    rig.fake.suspend(installation, true);
    let (s, j) = rig
        .deliver(&rig.fake.installation_delivery(installation, "suspend"))
        .await;
    assert_eq!(s, 202, "{j}");
    eventually!(
        "shown as revoked",
        rig.connection().await["revoked"] == true
    );
    // Let the workflow hear of it before the next change.
    tokio::time::sleep(Duration::from_secs(1)).await;
    rig.fake.forget_calls();
    rig.fake.put_pull(REPO, Pull::open(1, "ENG-1", "d"));
    // Longer than the floor: the timer would have read it by now.
    tokio::time::sleep(Duration::from_secs(7)).await;
    assert_eq!(rig.links(1).await, [] as [i64; 0]);
    assert_eq!(
        rig.fake.calls(),
        [] as [String; 0],
        "nothing is asked while revoked"
    );

    rig.fake.suspend(installation, false);
    let (s, _) = rig
        .deliver(&rig.fake.installation_delivery(installation, "unsuspend"))
        .await;
    assert_eq!(s, 202);
    eventually!("read again once back", rig.links(1).await == [GIT_OPEN]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_timer_finds_an_app_withdrawn_without_a_word(pool: PgPool) {
    let rig = rig(pool, 5, 0).await;
    let installation = rig.connect().await;
    rig.synced().await;
    rig.fake.uninstall(installation);
    eventually!("found revoked", rig.connection().await["revoked"] == true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn disconnecting_removes_the_app_and_ends_the_workflow(pool: PgPool) {
    let rig = rig(pool, 43_200, 1).await;
    let installation = rig.connect().await;
    let c = rig.synced().await;
    let connection = c["id"].as_str().unwrap();
    let path = format!("/workspaces/{}/integrations/github/{connection}", rig.ws);
    rig.call(Method::DELETE, &path, J::Null).await;
    assert!(!rig.fake.installed(installation));
    let client = rig
        .st
        .integrations
        .temporal
        .as_ref()
        .unwrap()
        .client()
        .await
        .unwrap();
    let handle = client.get_workflow_handle::<UntypedWorkflow>(format!("sync/{connection}"));
    eventually!("the workflow ends", {
        let described = handle
            .describe(WorkflowDescribeOptions::default())
            .await
            .unwrap();
        format!("{:?}", described.status()) == "Completed"
    });
    assert!(!rig.queue.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_killed_worker_loses_nothing_and_links_once(pool: PgPool) {
    const MANY: usize = 120;
    let mut rig = rig(pool, 43_200, MANY).await;
    let installation = rig.fake.install("ada", "acme", &[REPO]);
    for n in 1..=MANY {
        let mut pull = Pull::open(n as i64, &format!("ENG-{n}"), &format!("b{n}"));
        pull.updated = ago(600);
        rig.fake.put_pull(REPO, pull);
    }
    rig.finish_connect(installation).await;
    let count = async |rig: &Rig| -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM entities WHERE model = 'git_link' AND workspace_id = $1",
        )
        .bind(rig.ws)
        .fetch_one(&rig.st.pg)
        .await
        .unwrap()
    };
    let mut at_kill = 0;
    for _ in 0..3000 {
        at_kill = count(&rig).await;
        if at_kill >= 5 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    rig.kill_worker();
    assert!(
        (5..MANY as i64).contains(&at_kill),
        "killed midway, at {at_kill}"
    );
    rig.start_worker();
    // The dead worker's activity is given up after its heartbeat timeout (3 s here) and run again.
    eventually!(
        "every pull request is linked",
        count(&rig).await == MANY as i64,
        900
    );
    rig.synced().await;
    for n in 1..=MANY {
        assert_eq!(rig.links(n).await, [GIT_OPEN], "issue {n}");
        assert_eq!(rig.history_events(n, "linked").await, 1, "issue {n}");
    }
}
