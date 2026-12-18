//! Erasing a person: how they sign in, what belongs to them alone, and who they are in each
//! workspace.
//!
//! What goes: the account, every session, API key and registered phone of it, sign-in mails and
//! invitations to its address, its agent runs, its paid subscription (cancelled), and in each
//! workspace the memberships, the rows only they could
//! read (notifications, favorites, drafts, reminders, mail and document settings), their private
//! views and their push choices, and the tokens they granted to connectors (given back at the
//! provider, then erased). What stays: what they wrote where others read it, under the name
//! `DELETED_NAME` with no address. A workspace is never left without an owner: the only owner of
//! one is refused. The change log keeps what it recorded until it is compacted.
//!
//! Reached by the person themself, from the apps' settings after a mailed code (`web::account`,
//! TRK-172), and by the operator (`--erase-account`). A workspace whose only member they are
//! goes first, with them (`Space::alone`, `erase_workspace`, TRK-195); `erase` itself refuses
//! while one is left.
//! Owns: `plan`, `erase`, `Plan`, `DELETED_NAME`, `Exclusive`. Depends on: the engine (rows),
//! `auth`, `billing_stripe`.
use crate::authz::is_owner;
use crate::state::AppState;
use model::*;
use protocol::{Op, ServerMsg};
use sync_server::{testkit::system_ctx, transaction};
use uuid::Uuid;

/// One deletion at a time, on every replica: a Postgres advisory lock held by its own transaction.
/// Let go with [`Exclusive::release`] before answering, on every path. Only dropped, it would be
/// let go later, once the pool takes the connection back, and a retry right after the answer
/// could still find it held and be refused as "already being deleted" (TRK-227).
pub(crate) struct Exclusive(sqlx::Transaction<'static, sqlx::Postgres>);

impl Exclusive {
    /// The lock of `key`, or `None` while another request holds it.
    pub(crate) async fn take(pg: &sqlx::PgPool, key: &str) -> sqlx::Result<Option<Self>> {
        let mut tx = pg.begin().await?;
        let free: bool = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0)) AS "free!""#,
            key
        )
        .fetch_one(&mut *tx)
        .await?;
        Ok(free.then_some(Self(tx)))
    }

    /// Lets go of the lock now. Its transaction wrote nothing; should ending it fail, the
    /// connection is closed, which lets go too.
    pub(crate) async fn release(self) {
        if let Err(e) = self.0.rollback().await {
            tracing::warn!(error = %e, "a deletion lock was let go by closing its connection");
        }
    }
}

/// How long a deletion waits for the payment provider.
const CANCEL_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// How someone erased is shown beside what they wrote.
pub const DELETED_NAME: &str = "Deleted user";

/// The rows that are one person's alone, by the field naming them.
const THEIRS: [ModelKind; 12] = [
    ModelKind::Notification,
    ModelKind::NotificationState,
    ModelKind::Reminder,
    ModelKind::EmailPrefs,
    ModelKind::DocumentSubscription,
    ModelKind::SavedDraft,
    ModelKind::Favorite,
    ModelKind::IssueWorkspace,
    ModelKind::IssueCheckpoint,
    ModelKind::IssueSubscription,
    ModelKind::UserAvatar,
    ModelKind::UserBlock,
];

/// What erasing an account would do to one workspace.
pub struct Space {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    /// Rows to delete: what is theirs alone, and their memberships.
    rows: Vec<(ModelKind, Uuid)>,
    /// The person's own row, to be left nameless.
    named: bool,
    pub personal: usize,
    /// They are its only owner.
    pub only_owner: bool,
    /// The other people (agents do not count) who are members.
    pub others: i64,
    /// Its deletion was started and did not finish: it goes with them, whoever else is left.
    pub deleting: bool,
}

impl Space {
    /// Its only owner and its only member, so nobody could take it over; or already being
    /// deleted. It goes with them.
    pub fn alone(&self) -> bool {
        self.deleting || (self.only_owner && self.others == 0)
    }
}

pub struct Plan {
    pub account: Uuid,
    pub email: String,
    pub spaces: Vec<Space>,
}

impl Plan {
    /// The workspaces that need another owner, or to be deleted, first.
    pub fn blocked_by(&self) -> Vec<&str> {
        self.spaces
            .iter()
            .filter(|s| s.only_owner || s.deleting)
            .map(|s| s.slug.as_str())
            .collect()
    }
}

/// What erasing `account` would do. Changes nothing.
pub async fn plan(st: &AppState, account: Uuid) -> anyhow::Result<Plan> {
    let email = sqlx::query_scalar!(
        "SELECT email FROM accounts WHERE id = $1 AND kind = 0",
        account
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| anyhow::anyhow!("no such person's account"))?;
    let memberships = sqlx::query!(
        r#"SELECT w.workspace_id AS "id!", w.slug AS "slug!", w.name AS "name!",
                  w.deleting_at IS NOT NULL AS "deleting!",
                  (SELECT count(*) FROM workspace_members o JOIN accounts a ON a.id = o.account_id
                   WHERE o.workspace_id = w.workspace_id AND a.kind = 0 AND a.id <> $1
                     AND holds_role(o.workspace_id, o.account_id)) AS "others!"
           FROM workspaces_index w
           JOIN workspace_members m ON m.workspace_id = w.workspace_id
           WHERE m.account_id = $1 ORDER BY w.slug"#,
        account
    )
    .fetch_all(&st.pg)
    .await?;
    let mut spaces = Vec::new();
    for found in memberships {
        let (_, all) = st.store.everything(found.id).await?;
        let theirs = |r: &&Row| r.id_field("user_id") == Some(account);
        let personal: Vec<(ModelKind, Uuid)> = all
            .iter()
            .filter(|r| {
                (THEIRS.contains(&r.model) && theirs(r))
                    // Others' blocks of them name nobody once they are gone.
                    || (r.model == ModelKind::UserBlock && r.id_field("blocked_id") == Some(account))
                    || (r.model == ModelKind::View
                        && r.id_field("owner_id") == Some(account)
                        && r.get("shared") != Some(&Value::Bool(true)))
            })
            .map(|r| (r.model, r.id))
            .collect();
        let memberships = all
            .iter()
            .filter(|r| r.model == ModelKind::Membership && theirs(r))
            .map(|r| (r.model, r.id));
        // An owner is someone with the owner role who still has an account: agents do not count.
        let owners: Vec<Uuid> = all
            .iter()
            .filter(|r| {
                r.model == ModelKind::Membership
                    && r.id_field("team_id").is_none()
                    && is_owner(r.int("role"))
            })
            .filter_map(|r| r.id_field("user_id"))
            .collect();
        let only_owner = owners.contains(&account) && owners.iter().all(|o| *o == account);
        spaces.push(Space {
            id: found.id,
            slug: found.slug,
            name: found.name,
            others: found.others,
            deleting: found.deleting,
            personal: personal.len(),
            rows: personal.iter().copied().chain(memberships).collect(),
            named: all
                .iter()
                .any(|r| r.model == ModelKind::User && r.id == account),
            only_owner,
        });
    }
    Ok(Plan {
        account,
        email,
        spaces,
    })
}

/// Carry out `plan`. Refused, with nothing changed, while a workspace has no other owner. Safe to
/// run again after a failure part way.
pub async fn erase(st: &AppState, plan: &Plan) -> anyhow::Result<()> {
    let blocked = plan.blocked_by();
    anyhow::ensure!(
        blocked.is_empty(),
        "the only owner of {}: give it another owner, or delete it, first",
        blocked.join(", ")
    );
    let account = plan.account;
    for space in &plan.spaces {
        let mut ops: Vec<Op> = Vec::new();
        if space.named {
            ops.push(Op::Update {
                model: ModelKind::User,
                id: account,
                fields: [
                    ("name".into(), Value::Str(DELETED_NAME.into())),
                    ("email".into(), Value::Str(String::new())),
                ]
                .into_iter()
                .collect(),
            });
        }
        ops.extend(
            space
                .rows
                .iter()
                .map(|&(model, id)| Op::Delete { model, id }),
        );
        for batch in ops.chunks(150) {
            match st
                .engine
                .mutate(&system_ctx(space.id, account), transaction(batch.to_vec()))
                .await?
            {
                ServerMsg::Ack { .. } => {}
                other => anyhow::bail!("{}: refused: {other:?}", space.slug),
            }
        }
        // A deleted row is kept for a while to be restored: not these.
        sqlx::query!(
            "DELETE FROM deleted_rows WHERE workspace_id = $1 AND $2 = ANY(groups)",
            space.id,
            account
        )
        .execute(&st.pg)
        .await?;
    }
    // The tokens they granted to connectors are theirs: given back at the provider and erased
    // (ADR 0031). Their connections stay, revoked, for someone to connect again.
    let granted = sqlx::query!(
        "SELECT c.id, c.provider FROM connections c JOIN connector_tokens t ON t.connection_id = c.id
         WHERE c.created_by = $1",
        account
    )
    .fetch_all(&st.pg)
    .await?;
    // An installation's tokens (Slack, Sentry) are the installation's, not theirs (ADR 0032).
    let personal = |provider: &str| {
        st.integrations
            .get(provider)
            .is_none_or(|e| e.connector.description().personal_grant)
    };
    for connection in granted
        .into_iter()
        .filter(|c| personal(&c.provider))
        .map(|c| c.id)
    {
        let why = "the person who connected it was removed: connect again";
        crate::integrations::release(st, connection, why).await?;
    }
    let tokens = sqlx::query_scalar!("SELECT id FROM api_tokens WHERE account_id = $1", account)
        .fetch_all(&st.pg)
        .await?;
    let mut tx = st.pg.begin().await?;
    // First: it locks the account against news of a payment being applied meanwhile.
    crate::billing_stripe::close_account(st, &mut tx, account).await?;
    sqlx::query!(
        "DELETE FROM inbound_reply_tokens WHERE user_id = $1",
        account
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM push_prefs WHERE user_id = $1", account)
        .execute(&mut *tx)
        .await?;
    // Their links to chat accounts and what they had sent there.
    sqlx::query("DELETE FROM chat_identities WHERE account_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM chat_prefs WHERE user_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    // The reports they filed; reports about what they wrote stay until their time is up.
    sqlx::query("DELETE FROM content_reports WHERE reporter_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    // How many writes their agent runs made lately, and the lock of their run gate.
    sqlx::query("DELETE FROM ai_writes WHERE user_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM ai_gate_locks WHERE user_id = $1")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM email_cursors WHERE user_id = $1", account)
        .execute(&mut *tx)
        .await?;
    // What they asked agents and what was said back; the log of what was changed stays.
    sqlx::query!("DELETE FROM ai_runs WHERE created_by = $1", account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM connect_states WHERE account_id = $1", account)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM magic_links WHERE email = $1", plan.email)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM mail_suppressed WHERE address = lower($1)")
        .bind(&plan.email)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM invitations WHERE email = $1", plan.email)
        .execute(&mut *tx)
        .await?;
    // Takes the sessions, keys, registered phones and memberships with it.
    sqlx::query!("DELETE FROM accounts WHERE id = $1", account)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // Their subscription stops now where the provider answers; the periodic pass tries again.
    match tokio::time::timeout(CANCEL_WAIT, crate::billing_stripe::cancel_due(st)).await {
        Ok(Err(e)) => tracing::warn!(error = %e, "cancelling subscriptions failed"),
        Err(_) => tracing::warn!("cancelling subscriptions takes long: left to the next pass"),
        Ok(Ok(())) => {}
    }
    // Close what is open under them, on every replica.
    for space in &plan.spaces {
        for token in &tokens {
            st.hub.publish_revoked(space.id, *token).await;
        }
    }
    Ok(())
}
