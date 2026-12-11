//! Sentry's issue-link component: create a Tracklet issue from a Sentry issue, or link one.
//!
//! Owns: `create`, `link`, `finish`, `write_link` (table `sentry_issue_links`).
//! Must not: read a status from a body.
use super::request::*;
use super::*;

pub(super) async fn create(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (sentry, v) = match verified(&st, &address, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let a = match asked(&st, v).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let actor = connector_actor_id(a.at.ws, NAME);
    let ctx = system_ctx(a.at.ws, actor);
    let Ok(view) = api::view_as(&st, &ctx).await else {
        return say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        );
    };
    let team_key = field(&a.fields, "team", 20);
    let Some(team) = api::resolve_team(&view, &team_key).filter(|_| !team_key.is_empty()) else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    // One issue per Sentry issue, however often Sentry asks: under a lock, the one made before.
    let Ok(mut lock) = st.pg.begin().await else {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    };
    let key = format!("sentry-create:{}:{}", a.at.id, a.issue);
    if sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&key)
        .execute(&mut *lock)
        .await
        .is_err()
    {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    let made: Option<Uuid> = sqlx::query_scalar(
        "SELECT issue_id FROM sentry_issue_links
         WHERE connection_id = $1 AND sentry_issue = $2 AND created",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .fetch_optional(&mut *lock)
    .await
    .ok()
    .flatten();
    let id = match made {
        Some(id) => id,
        None => {
            let link = sentry.issue_url(&a.at.org, &a.issue).unwrap_or_default();
            let title = field(&a.fields, "title", 250);
            let title = if title.is_empty() {
                "Sentry issue".to_string()
            } else {
                title
            };
            let mut description = field(&a.fields, "description", 4000);
            if !description.is_empty() {
                description.push_str("\n\n");
            }
            description.push_str(&format!("From Sentry: {link} (by {})", a.actor));
            let new: NewIssue = match serde_json::from_value(json!({
                "team": team.to_string(), "title": title, "description": description,
            })) {
                Ok(n) => n,
                Err(_) => return say(StatusCode::BAD_REQUEST, "That issue could not be read."),
            };
            let id = match api::create_in(&st, &ctx, &view, new, a.at.by).await {
                Ok(id) => id,
                Err(e) => {
                    tracing::warn!(ws = %a.at.ws, error = %e.1, "an issue from Sentry was refused");
                    return say(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "Tracklet refused this issue.",
                    );
                }
            };
            let kept = sqlx::query(
                "INSERT INTO sentry_issue_links
                     (connection_id, sentry_issue, issue_id, workspace_id, project, created)
                 VALUES ($1, $2, $3, $4, $5, true) ON CONFLICT DO NOTHING",
            )
            .bind(a.at.id)
            .bind(&a.issue)
            .bind(id)
            .bind(a.at.ws)
            .bind(&a.project)
            .execute(&mut *lock)
            .await;
            if kept.is_err() {
                return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
            }
            id
        }
    };
    if lock.commit().await.is_err() {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    finish(&st, &sentry, &a, team, id).await
}

pub(super) async fn link(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (sentry, v) = match verified(&st, &address, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let a = match asked(&st, v).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let ctx = system_ctx(a.at.ws, connector_actor_id(a.at.ws, NAME));
    let Ok(view) = api::view_as(&st, &ctx).await else {
        return say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        );
    };
    // An identifier only, looked up in this connection's workspace.
    let wanted = field(&a.fields, "issue", 40).to_ascii_uppercase();
    let identifier_like = wanted.split_once('-').is_some_and(|(k, n)| {
        !k.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    });
    let Some(row) = identifier_like
        .then(|| api::resolve_issue(&view, &wanted))
        .flatten()
    else {
        return not_reachable();
    };
    let Some(team) = row.id_field("team_id") else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    let kept = sqlx::query(
        "INSERT INTO sentry_issue_links
             (connection_id, sentry_issue, issue_id, workspace_id, project, created)
         VALUES ($1, $2, $3, $4, $5, false) ON CONFLICT DO NOTHING",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .bind(row.id)
    .bind(a.at.ws)
    .bind(&a.project)
    .execute(&st.pg)
    .await;
    if kept.is_err() {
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
