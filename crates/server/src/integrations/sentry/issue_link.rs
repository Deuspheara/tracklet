//! Sentry's issue-link component: create a Tracklet issue from a Sentry issue, or link one.
//!
//! Owns: `create`, `link`, `finish`, `write_link` (table `sentry_issue_links`).
//! Must not: read a status from a body.
use super::request::*;
use super::*;
use super::{links, new_issue};

/// Sentry's request, checked, and what Sentry's actor sees of the workspace.
#[allow(clippy::result_large_err)]
async fn received(
    st: &AppState,
    address: &str,
    headers: &HeaderMap,
    body: Body,
) -> Result<(Arc<Sentry>, Asked, sync_server::AuthCtx, api::View), Response> {
    let (sentry, v) = verified(st, address, headers, body).await?;
    let a = asked(st, v).await?;
    let ctx = system_ctx(a.at.ws, connector_actor_id(a.at.ws, NAME));
    let view = api::view_as(st, &ctx).await.map_err(|_| {
        say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        )
    })?;
    Ok((sentry, a, ctx, view))
}

pub(super) async fn create(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (sentry, a, ctx, view) = match received(&st, &address, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let team_key = field(&a.fields, "team", 20);
    let Some(team) = api::resolve_team(&view, &team_key).filter(|_| !team_key.is_empty()) else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    match new_issue::once(&st, &sentry, &ctx, &view, &a, team).await {
        Ok(id) => finish(&st, &sentry, &a, team, id).await,
        Err(r) => r,
    }
}

/// The identifier typed in the `issue` field, when it looks like one.
fn identifier(a: &Asked) -> Option<String> {
    let wanted = field(&a.fields, "issue", 40).to_ascii_uppercase();
    let like = wanted.split_once('-').is_some_and(|(k, n)| {
        !k.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    });
    like.then_some(wanted)
}

pub(super) async fn link(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (sentry, a, _, view) = match received(&st, &address, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    // An identifier only, looked up in this connection's workspace.
    let Some(row) = identifier(&a).and_then(|wanted| api::resolve_issue(&view, &wanted)) else {
        return not_reachable();
    };
    let Some(team) = row.id_field("team_id") else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    if links::keep_linked(&st.pg, &a, row.id).await.is_err() {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    finish(&st, &sentry, &a, team, row.id).await
}

/// The link on the issue, then the answer Sentry keeps.
pub(super) async fn finish(
    st: &AppState,
    sentry: &Sentry,
    a: &Asked,
    team: Uuid,
    id: Uuid,
) -> Response {
    let seen = read(sentry, &a.at, &a.issue).await;
    let shown = Shown {
        short_id: seen.as_ref().map_or(String::new(), |s| s.short_id.clone()),
        title: seen.as_ref().map_or(String::new(), |s| s.title.clone()),
        resolved: seen.as_ref().is_some_and(|s| s.status == "resolved"),
    };
    if let Err(e) = write_link(st, sentry, &a.at, &a.issue, &a.project, team, id, &shown).await {
        tracing::warn!(ws = %a.at.ws, error = %e, "the Sentry link was not written");
    }
    let Ok(Some(team_row)) = st.store.get(a.at.ws, ModelKind::Team, team).await else {
        return not_reachable();
    };
    let Ok(Some(issue)) = st.store.get(a.at.ws, ModelKind::Issue, id).await else {
        return not_reachable();
    };
    let key = team_row.str("key").to_string();
    let url = crate::integrations::slack::page(
        st,
        a.at.ws,
        &format!("issue/{key}-{}", issue.int("number")),
    )
    .await;
    answer(url, &key, issue.int("number"))
}

pub(super) struct Shown {
    pub(super) short_id: String,
    pub(super) title: String,
    pub(super) resolved: bool,
}

/// The `ExternalLink` row of a Sentry issue on issue `id`, written as Sentry's actor.
#[allow(clippy::too_many_arguments)]
pub(super) async fn write_link(
    st: &AppState,
    sentry: &Sentry,
    at: &Installed,
    issue: &str,
    project: &str,
    team: Uuid,
    id: Uuid,
    shown: &Shown,
) -> anyhow::Result<()> {
    let url = sentry
        .issue_url(&at.org, issue)
        .ok_or_else(|| anyhow::anyhow!("no address"))?;
    if !is_external_url(&url) {
        anyhow::bail!("Sentry's address cannot be shown");
    }
    let source = external_source_id(at.ws, NAME, project, EXTERNAL_ISSUE, issue);
    let link_id = external_link_id(id, source);
    let now = st.engine.clock.now_ms();
    let state = if shown.resolved { GIT_CLOSED } else { GIT_OPEN };
    let existing = st
        .store
        .get(at.ws, ModelKind::ExternalLink, link_id)
        .await?;
    let title: String = shown.title.chars().take(MAX_GIT_TITLE).collect();
    let reference: String = shown.short_id.chars().take(MAX_GIT_REFERENCE).collect();
    let op = match existing {
        Some(_) => {
            let mut fields = Fields::new();
            fields.insert("state".into(), model::Value::Int(state));
            if !title.is_empty() {
                fields.insert("title".into(), model::Value::Str(title));
            }
            fields.insert("source_updated_at".into(), model::Value::Int(now));
            Op::Update {
                model: ModelKind::ExternalLink,
                id: link_id,
                fields,
            }
        }
        None => Op::Insert {
            model: ModelKind::ExternalLink,
            id: link_id,
            fields: ExternalLink {
                id: link_id,
                team_id: team,
                issue_id: id,
                source_id: source,
                provider: NAME.into(),
                kind: EXTERNAL_ISSUE,
                repo: project.to_string(),
                number: issue.parse().unwrap_or(0),
                reference,
                title,
                url,
                state,
                closing: false,
                created_at: now,
                source_updated_at: now,
            }
            .to_fields(),
        },
    };
    mutate(st, at.ws, vec![op]).await
}
