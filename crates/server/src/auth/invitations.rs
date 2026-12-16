//! Sending a workspace invitation and accepting one.
//!
//! Owns: the two steps of an invitation's life behind `auth`'s routes. Not allowed: routes, or
//! deciding who may invite (the handler asks `authz`).
use super::{store, system_mutate, user_entity_ops};
use crate::{authz, error::*, i18n::Lang, mail, state::*, throttle};
use model::*;
use protocol::Op;
use sync_server::{AuthCtx, Scopes, Store};
use uuid::Uuid;

/// Invitation mails in an hour: to one address, and from one account. Each is a mail sent in
/// our name to someone who may not have asked for it (TRK-285).
const INVITES_PER_ADDRESS: u32 = 5;
const INVITES_PER_ACCOUNT: u32 = 100;

pub(super) struct Invitee {
    pub(super) email: String,
    pub(super) role: i64,
    pub(super) team_id: Option<Uuid>,
}

/// Store an invitation of `who` to `ws` and mail it: the code that accepts it.
pub(super) async fn send(
    st: &AppState,
    inviter: Uuid,
    ws: Uuid,
    who: Invitee,
    lang: Lang,
) -> ApiResult<String> {
    let bucket = format!("invite:account:{inviter}");
    throttle::allow_per(st, &bucket, INVITES_PER_ACCOUNT, 3600).await?;
    let bucket = throttle::email_bucket("invite", &who.email);
    throttle::allow_per(st, &bucket, INVITES_PER_ADDRESS, 3600).await?;
    let token = new_token("inv");
    let invitation = store::NewInvitation {
        hash: hash_token(&token),
        workspace: ws,
        email: &who.email,
        role: who.role as i16,
        team: who.team_id,
        by: inviter,
    };
    store::replace_invitation(&st.pg, invitation).await?;
    mail_code(st, inviter, ws, &who.email, &token, lang).await?;
    Ok(token)
}

async fn mail_code(
    st: &AppState,
    inviter: Uuid,
    ws: Uuid,
    email: &str,
    token: &str,
    lang: Lang,
) -> ApiResult<()> {
    let (inviter, workspace) = store::invitation_names(&st.pg, inviter, ws).await?;
    let message =
        mail::invitation_message(&st.cfg.public_url, email, token, &inviter, &workspace, lang);
    let sent = st.mailer.send(email, message).await;
    if sent.is_ok() {
        crate::mail_count::record(&st.pg, Some(ws), crate::mail_count::Kind::Invitation).await;
    }
    if let Err(e) = sent {
        tracing::error!(error = %e, "invitation mail could not be sent");
        // A development server hands the code back instead.
        if !st.cfg.dev_auth {
            return Err(ApiError(
                axum::http::StatusCode::BAD_GATEWAY,
                "the invitation was created, but the email could not be sent: copy its link in \
                 Settings, Members"
                    .into(),
            ));
        }
    }
    Ok(())
}

/// Join `account` to the workspace its invitation code names: that workspace.
pub(super) async fn accept(st: &AppState, account: Uuid, token: &str) -> ApiResult<Uuid> {
    let claimed = claim(st, account, &hash_token(token)).await?;
    let ws = claimed.workspace_id;
    store::keep_member(&st.pg, ws, account).await?;
    // The invited team may have been deleted since.
    let mut teams: Vec<Uuid> = claimed.team_id.into_iter().collect();
    if let Some(t) = claimed.team_id
        && st.store.get(ws, ModelKind::Team, t).await?.is_none()
    {
        teams.clear();
    }
    add_missing_rows(st, ws, account, claimed.role as i64, &teams).await?;
    Ok(ws)
}

async fn claim(st: &AppState, account: Uuid, hash: &[u8]) -> ApiResult<store::Claimed> {
    let gone = || ApiError::bad("invalid or expired invitation");
    let invited = store::invited(&st.pg, hash).await?.ok_or_else(gone)?;
    let email = store::account_email(&st.pg, account).await?;
    // Checked before consuming: a wrong account must not burn someone else's invitation.
    if email != invited.email {
        return Err(ApiError::forbidden(
            "this invitation was sent to a different email",
        ));
    }
    // Old invitations carry no sender; they expire within days.
    if let Some(user_id) = invited.invited_by {
        let inviter = AuthCtx {
            user_id,
            workspace_id: invited.workspace_id,
            scopes: Scopes::FULL,
            system: false,
            token: None,
        };
        if !authz::is_admin(st.engine.principal(&inviter).await?.role) {
            return Err(gone());
        }
    }
    store::claim_invitation(&st.pg, hash)
        .await?
        .ok_or_else(gone)
}

/// Someone already in the workspace (or removed from it) keeps their rows and role: the
/// invitation only adds what is missing.
async fn add_missing_rows(
    st: &AppState,
    ws: Uuid,
    account: Uuid,
    role: i64,
    teams: &[Uuid],
) -> ApiResult<()> {
    let mut ops = vec![];
    for op in user_entity_ops(st, account, role, teams).await? {
        let Op::Insert { model, id, .. } = &op else {
            continue;
        };
        if st.store.get(ws, *model, *id).await?.is_none() {
            ops.push(op);
        }
    }
    if !ops.is_empty() {
        system_mutate(st, ws, account, ops).await?;
    }
    Ok(())
}
