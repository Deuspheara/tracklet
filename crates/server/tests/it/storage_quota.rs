//! The storage quota counts the files that are still attached: a deleted attachment gives its
//! room back. Needs the object store, like `attachments`.
use crate::attachments::{Srv, presign_body, start_with};
use model::*;
use object_store::{ObjectStoreExt, path::Path as OPath};
use protocol::Op;
use serde_json::{Value as J, json};
use server::{billing::BillingConfig, config::Config};
use sqlx::PgPool;
use sync_server::{AuthCtx, Store};
use uuid::Uuid;

/// Two of these do not fit in the 1 MB of the test.
const SIZE: usize = 600 * 1024;

struct Case {
    srv: Srv,
    pool: PgPool,
    token: String,
    account: Uuid,
    user: Uuid,
    ws: Uuid,
    team: Uuid,
    issue: Uuid,
}

async fn case(pool: PgPool) -> Option<Case> {
    let tweak = |c: &mut Config| {
        c.billing = BillingConfig::Mock { accounts: vec![] };
        c.quotas.free_storage_mb = 1;
    };
    let srv = start_with(pool.clone(), tweak).await?;
    let (token, account) = srv.login("alice@example.com").await;
    let body =
        json!({"name": "Acme", "slug": "acme-room", "team_name": "Engineering", "team_key": "ENG"});
    let (s, made) = srv.post("/workspaces", Some(&token), body).await;
    assert_eq!(s, 200, "{made}");
    let id = |v: &J| v.as_str().unwrap().parse::<Uuid>().unwrap();
    let (ws, team) = (id(&made["id"]), id(&made["team_id"]));
    let body = json!({"workspace": ws, "team": "ENG", "title": "Has files"});
    let (s, issue) = srv.post("/api/v1/issues", Some(&token), body).await;
    assert_eq!(s, 200, "{issue}");
    let user = srv.st.authenticate(&token).await.unwrap().account_id;
    Some(Case {
        srv,
        pool,
        token,
        account,
        user,
        ws,
        team,
        issue: id(&issue["id"]),
    })
}

impl Case {
    /// Upload a file of `SIZE` bytes: its key, or the status that refused it.
    async fn upload(&self, name: &str) -> Result<String, u16> {
        let ask = presign_body(self.ws, self.issue, name, SIZE as i64, "image/png");
        let path = "/api/attachments/presign";
        let (s, link) = self.srv.post(path, Some(&self.token), ask).await;
        if s != 200 {
            return Err(s);
        }
        let put = self
            .srv
            .http
            .put(link["url"].as_str().unwrap())
            .header("content-type", "image/png")
            .body(vec![0u8; SIZE]);
        match put.send().await.unwrap().status().as_u16() {
            200 => Ok(link["s3_key"].as_str().unwrap().to_string()),
            s => Err(s),
        }
    }

    async fn attach(&self, key: &str) -> Uuid {
        self.srv
            .insert_attachment(self.ws, self.user, self.team, self.issue, key, SIZE as i64)
            .await
    }

    async fn apply(&self, op: Op) {
        let ctx = AuthCtx {
            user_id: self.user,
            workspace_id: self.ws,
            scopes: sync_server::Scopes::FULL,
            system: false,
            token: None,
        };
        let tx = sync_server::testkit::tx(vec![op]);
        self.srv.st.engine.mutate(&ctx, tx).await.unwrap();
    }

    async fn delete(&self, model: ModelKind, id: Uuid) {
        self.apply(Op::Delete { model, id }).await;
    }

    async fn used(&self) -> i64 {
        server::billing::storage(&self.srv.st, self.account)
            .await
            .unwrap()
            .0
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deleted_attachment_gives_its_room_back(pool: PgPool) {
    let Some(c) = case(pool).await else { return };
    let first = c.upload("a.png").await.unwrap();
    let row = c.attach(&first).await;
    assert_eq!(c.used().await, SIZE as i64);
    assert_eq!(c.upload("b.png").await, Err(413));

    c.delete(ModelKind::Attachment, row).await;
    assert_eq!(c.used().await, 0);
    let second = c.upload("b.png").await.unwrap();

    // Deleting the issue deletes what is attached to it.
    c.attach(&second).await;
    c.delete(ModelKind::Issue, c.issue).await;
    assert_eq!(c.used().await, 0);
}

impl Case {
    /// Make every mark and upload `days` older.
    async fn days_pass(&self, days: i32) {
        sqlx::query(
            "UPDATE storage_files SET created_at = created_at - make_interval(days => $1),
                 unlisted_at = unlisted_at - make_interval(days => $1),
                 removed_at = removed_at - make_interval(days => $1)",
        )
        .bind(days)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn erase(&self) -> u64 {
        server::billing::erase_unlisted(&self.srv.st, self.ws)
            .await
            .unwrap()
    }

    async fn in_store(&self, key: &str) -> bool {
        let blobs = self.srv.st.blobs.as_ref().unwrap();
        blobs.s3.head(&OPath::from(key)).await.is_ok()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_file_is_erased_a_month_after_its_last_row_is_deleted(pool: PgPool) {
    let Some(c) = case(pool).await else { return };
    let key = c.upload("a.png").await.unwrap();
    let row = c.attach(&key).await;
    let twin = c.attach(&key).await;

    // Another row still names the file: it is counted again, and kept.
    c.delete(ModelKind::Attachment, twin).await;
    assert_eq!(c.erase().await, 0);
    assert_eq!(c.used().await, SIZE as i64);
    c.days_pass(31).await;
    assert_eq!(c.erase().await, 0);
    assert!(c.in_store(&key).await);

    // Undone within the month: counted again.
    let gone = c.srv.st.store.get(c.ws, ModelKind::Attachment, row).await;
    let gone = gone.unwrap().unwrap();
    c.delete(ModelKind::Attachment, row).await;
    assert_eq!(c.used().await, 0);
    assert_eq!(c.erase().await, 0);
    assert!(c.in_store(&key).await, "kept for the undo");
    c.apply(Op::Insert {
        model: ModelKind::Attachment,
        id: row,
        fields: gone.fields,
    })
    .await;
    assert_eq!(c.used().await, SIZE as i64);

    c.delete(ModelKind::Attachment, row).await;
    c.days_pass(29).await;
    assert_eq!(c.erase().await, 0);
    assert!(c.in_store(&key).await, "kept for the undo");
    c.days_pass(2).await;
    assert_eq!(c.erase().await, 1);
    assert!(!c.in_store(&key).await);
}

/// A client that was offline attaches its file whenever it comes back, and uploads made before
/// there were marks look the same: neither is ever erased.
#[sqlx::test(migrations = "../../migrations")]
async fn an_upload_never_attached_stops_counting_and_is_kept(pool: PgPool) {
    let Some(c) = case(pool).await else { return };
    let key = c.upload("a.png").await.unwrap();
    assert_eq!(c.erase().await, 0);
    assert_eq!(c.used().await, SIZE as i64, "it may still be attached");
    for _ in 0..3 {
        c.days_pass(40).await;
        assert_eq!(c.erase().await, 0);
    }
    assert_eq!(c.used().await, 0);
    assert!(c.in_store(&key).await);

    c.attach(&key).await;
    assert_eq!(c.used().await, SIZE as i64);
}

/// Files waiting to be erased may take as much room as the quota, and no more.
#[sqlx::test(migrations = "../../migrations")]
async fn deleting_and_uploading_in_turn_stores_no_more(pool: PgPool) {
    let Some(c) = case(pool).await else { return };
    for turn in 0..3 {
        let key = c.upload(&format!("{turn}.png")).await.unwrap();
        let row = c.attach(&key).await;
        c.delete(ModelKind::Attachment, row).await;
    }
    assert_eq!(c.used().await, 0);
    assert_eq!(c.upload("more.png").await, Err(413));
    c.days_pass(31).await;
    assert_eq!(c.erase().await, 3);
    assert!(c.upload("more.png").await.is_ok());
}
