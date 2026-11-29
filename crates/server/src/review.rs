//! The way in for the people who review the phone apps for a store: one address that takes one
//! fixed code, so that no mailbox is needed, and reaches one workspace of made-up data.
//!
//! Off unless `REVIEW_EMAIL`, `REVIEW_CODE` and `REVIEW_WORKSPACE` are all set. A code is asked
//! within the same limits as a mailed one. Every session of the address is limited to the review
//! workspace, such a session may not make or join workspaces or make keys, and the code is
//! refused if the account belongs to any other workspace. Removing the settings ends the sessions
//! at the next start.
//! Owns: `session_limit`, `admit`, `close`, `provision`. Depends on: `auth`.
use crate::{
    auth::{account_for_email, add_workspace, system_mutate, user_entity_ops},
    config::ReviewConfig,
    error::*,
    state::*,
};
use model::*;
use protocol::Op;
use sync_server::Store;
use uuid::Uuid;

/// The review workspace's first owner: an address nothing can be mailed to.
const OWNER: &str = "owner@review.invalid";
/// What the review account is called.
const NAME: &str = "App Review";

/// The settings, when `email` is the review address.
fn of<'a>(st: &'a AppState, email: &str) -> Option<&'a ReviewConfig> {
    st.cfg.review.as_ref().filter(|r| r.email == email)
}

/// Whether `email` is the review address: it is mailed nothing.
pub fn is_address(st: &AppState, email: &str) -> bool {
    of(st, email).is_some()
}

/// Whether `code` is the fixed one of the review address `email`.
pub fn is_code(st: &AppState, email: &str, code: &str) -> bool {
    // Hashes are compared, so the time taken says nothing of how much of the code was right.
    of(st, email).is_some_and(|r| hash_token(&r.code) == hash_token(code))
}

async fn workspace(st: &AppState, slug: &str) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT workspace_id FROM workspaces_index WHERE slug = $1",
        slug
    )
    .fetch_optional(&st.pg)
    .await?)
}

/// Let the fixed code in only while the account reaches the review workspace and no other.
pub async fn admit(st: &AppState, email: &str) -> ApiResult<()> {
    let refused = || ApiError::forbidden("the review account is not set up");
    let review = of(st, email).ok_or_else(refused)?;
    let wanted = workspace(st, &review.workspace)
        .await?
        .ok_or_else(refused)?;
    let member_of = sqlx::query_scalar!(
        "SELECT m.workspace_id FROM workspace_members m
         JOIN accounts a ON a.id = m.account_id WHERE a.email = $1",
        email
    )
    .fetch_all(&st.pg)
    .await?;
    if member_of != [wanted] {
        tracing::error!("the review account must belong to the review workspace alone");
        return Err(refused());
    }
    Ok(())
}

/// The workspace a new session of `account` is limited to: the review workspace for the review
/// account, however it signs in.
pub async fn session_limit(st: &AppState, account: Uuid) -> ApiResult<Option<Uuid>> {
    let Some(review) = &st.cfg.review else {
        return Ok(None);
    };
    let email = sqlx::query_scalar!("SELECT email FROM accounts WHERE id = $1", account)
        .fetch_one(&st.pg)
        .await?;
    if email != review.email {
        return Ok(None);
    }
    let limit = workspace(st, &review.workspace).await?;
    limit
        .map(Some)
        .ok_or_else(|| ApiError::forbidden("the review account is not set up"))
}

/// With review sign-in off, end the sessions it made: only they are limited to a workspace.
pub async fn close(st: &AppState) -> Result<(), sqlx::Error> {
    if st.cfg.review.is_some() {
        return Ok(());
    }
    let ended =
        sqlx::query!("DELETE FROM api_tokens WHERE kind = 'session' AND workspace_id IS NOT NULL")
            .execute(&st.pg)
            .await?
            .rows_affected();
    if ended > 0 {
        tracing::info!(ended, "review sign-in is off: its sessions were ended");
    }
    Ok(())
}

/// Make the review workspace with its made-up issues, and the account in it, as far as they are
/// not there yet. Returns what was done.
pub async fn provision(st: &AppState) -> ApiResult<Vec<String>> {
    let Some(review) = st.cfg.review.clone() else {
        return Err(ApiError::bad(
            "set REVIEW_EMAIL, REVIEW_CODE and REVIEW_WORKSPACE first",
        ));
    };
    let mut done = vec![];
    // An address someone uses already is not made into the review account.
    let elsewhere = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM workspace_members m
           JOIN accounts a ON a.id = m.account_id
           LEFT JOIN workspaces_index w ON w.workspace_id = m.workspace_id
           WHERE a.email = $1 AND w.slug IS DISTINCT FROM $2"#,
        review.email,
        review.workspace
    )
    .fetch_one(&st.pg)
    .await?;
    if elsewhere > 0 {
        return Err(ApiError::bad(
            "REVIEW_EMAIL already belongs to another workspace: give an address of its own",
        ));
    }
    let ws = match workspace(st, &review.workspace).await? {
        Some(ws) => {
            // Made here, or it is someone's own workspace and stays untouched.
            let ours = sqlx::query_scalar!(
                r#"SELECT EXISTS(SELECT 1 FROM workspace_members m JOIN accounts a ON a.id = m.account_id
                   WHERE m.workspace_id = $1 AND a.email = $2) AS "ours!""#,
                ws,
                OWNER
            )
            .fetch_one(&st.pg)
            .await?;
            if !ours {
                return Err(ApiError::bad(
                    "REVIEW_WORKSPACE names a workspace that was not made for review",
                ));
            }
            ws
        }
        None => {
            let (owner, _) = account_for_email(st, OWNER).await?;
            let slug = &review.workspace;
            let (ws, _) = add_workspace(st, owner, "Review demo", slug, "Product", "DEMO").await?;
            done.push(format!("workspace {slug} made"));
            ws
        }
    };
    let (account, _) = account_for_email(st, &review.email).await?;
    let team = team_of(st, ws).await?;
    if st.store.get(ws, ModelKind::User, account).await?.is_none() {
        sqlx::query!("UPDATE accounts SET name = $2 WHERE id = $1", account, NAME)
            .execute(&st.pg)
            .await?;
        sqlx::query!(
            "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
            ws,
            account
        )
        .execute(&st.pg)
        .await?;
        let ops = user_entity_ops(st, account, ROLE_MEMBER, &[team]).await?;
        system_mutate(st, ws, account, ops).await?;
        done.push("review account added".into());
    }
    if !has_issues(st, ws).await? {
        let ops = made_up(st, ws, team, account).await?;
        system_mutate(st, ws, account, ops).await?;
        done.push("made-up issues added".into());
    }
    if done.is_empty() {
        done.push("everything was there already".into());
    }
    Ok(done)
}

async fn rows(st: &AppState, ws: Uuid) -> ApiResult<Vec<Row>> {
    let (_, rows) = st.store.everything(ws).await?;
    Ok(rows)
}

async fn team_of(st: &AppState, ws: Uuid) -> ApiResult<Uuid> {
    let rows = rows(st, ws).await?;
    let team = rows.iter().find(|r| r.model == ModelKind::Team);
    team.map(|t| t.id)
        .ok_or_else(|| ApiError::bad("the review workspace has no team"))
}

async fn has_issues(st: &AppState, ws: Uuid) -> ApiResult<bool> {
    Ok(rows(st, ws)
        .await?
        .iter()
        .any(|r| r.model == ModelKind::Issue))
}

/// Title, status kind, priority, whether the reviewer has it, description and a comment.
const ISSUES: [(&str, i64, i64, bool, &str, &str); 8] = [
    (
        "Welcome: start here",
        STATE_STARTED,
        2,
        true,
        "This workspace holds **made-up data** for trying the app.\n\n- Open an issue and comment on it\n- Change its status or priority\n- File a new issue with the button below the list",
        "Everything here can be changed freely.",
    ),
    (
        "Checkout button is hard to reach on small screens",
        STATE_TODO,
        1,
        true,
        "On a 4.7 inch screen the button sits under the keyboard.",
        "Reproduced on the oldest test phone.",
    ),
    (
        "Add a dark variant of the order summary",
        STATE_TODO,
        3,
        true,
        "The summary stays light when the rest of the app is dark.",
        "",
    ),
    (
        "Search forgets the last filter",
        STATE_STARTED,
        2,
        false,
        "Leaving search and coming back clears the filter.",
        "Likely the same cause as the sort order.",
    ),
    (
        "Receipts arrive twice for gift orders",
        STATE_BACKLOG,
        2,
        false,
        "Only when the buyer and the recipient share an address.",
        "",
    ),
    (
        "Write the help page about returns",
        STATE_BACKLOG,
        4,
        false,
        "Cover time limits, labels and refunds.",
        "",
    ),
    (
        "Photos upload in the wrong order",
        STATE_DONE,
        3,
        true,
        "Order them by the time they were chosen.",
        "Fixed and checked.",
    ),
    (
        "Try a shorter sign-up form",
        STATE_CANCELED,
        0,
        false,
        "Kept for the record: the longer form did better.",
        "",
    ),
];

async fn made_up(st: &AppState, ws: Uuid, team: Uuid, account: Uuid) -> ApiResult<Vec<Op>> {
    let rows = rows(st, ws).await?;
    let now = st.engine.clock.now_ms();
    let mut ops = vec![];
    let mut before: Option<String> = None;
    for (at, (title, kind, priority, mine, description, comment)) in ISSUES.into_iter().enumerate()
    {
        let state = rows
            .iter()
            .find(|r| r.model == ModelKind::WorkflowState && r.int("kind") == kind)
            .ok_or_else(|| ApiError::bad("the review team lacks a status"))?;
        let id = Uuid::now_v7();
        let sort_key = fracindex::between(before.as_deref(), None);
        before = Some(sort_key.clone());
        // Filed over the past days, newest first.
        let created_at = now - (at as i64 + 1) * 7 * 60 * 60 * 1000;
        let issue = Issue {
            id,
            team_id: team,
            // Assigned by the engine.
            number: 0,
            title: title.into(),
            description: LoroBytes(markdown::from_markdown(description)),
            state_id: state.id,
            priority,
            assignee_id: mine.then_some(account),
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key,
            creator_id: account,
            created_at,
            archived_at: None,
        };
        ops.push(insert(id, &issue));
        if !comment.is_empty() {
            let said = Uuid::now_v7();
            let comment = Comment {
                id: said,
                team_id: team,
                issue_id: id,
                author_id: account,
                body: LoroBytes(markdown::from_markdown(comment)),
                parent_id: None,
                created_at: created_at + 60_000,
            };
            ops.push(insert(said, &comment));
        }
    }
    Ok(ops)
}

fn insert<E: Entity>(id: Uuid, row: &E) -> Op {
    Op::Insert {
        model: E::META.kind,
        id,
        fields: row.to_fields(),
    }
}
