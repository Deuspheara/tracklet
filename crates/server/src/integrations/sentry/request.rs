//! What Sentry sent: the installation, the signature, the asked issue and its team.
//!
//! Owns: `Installed`, `installed`, `verified` (the signature over the exact body), `Asked`, `asked`, `takes`.
//! Must not: take a status, a host or an address from a body.
use super::*;

/// One installation, as Tracklet keeps it.
pub(super) struct Installed {
    pub(super) id: Uuid,
    pub(super) ws: Uuid,
    pub(super) org: String,
    pub(super) external: String,
    /// The admin who connected it: issues made from Sentry are theirs (Sentry's actor writes
    /// them; a connector's actor is no user).
    pub(super) by: Uuid,
}

impl Installed {
    pub(super) fn reference(&self) -> ConnectionRef {
        ConnectionRef::new(Provider::Sentry, self.external.clone())
            .local(self.id)
            .account(self.org.clone())
    }
}

pub(super) async fn installed(st: &AppState, installation: &str) -> Option<Installed> {
    let row: Option<(Uuid, Uuid, String, Uuid)> = sqlx::query_as(
        "SELECT id, workspace_id, account, created_by FROM connections
         WHERE provider = 'sentry' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(installation)
    .fetch_optional(&st.pg)
    .await
    .ok()
    .flatten();
    let (id, ws, org, by) = row?;
    Some(Installed {
        id,
        ws,
        org,
        external: installation.to_string(),
        by,
    })
}

/// The request's JSON, once its signature holds.
// An axum answer, made once per request: boxing it would buy nothing.
#[allow(clippy::result_large_err)]
pub(super) async fn verified(
    st: &AppState,
    address: &str,
    headers: &HeaderMap,
    body: Body,
) -> Result<(Arc<Sentry>, Value), Response> {
    let Some(sentry) = st.integrations.sentry.clone() else {
        return Err(say(
            StatusCode::NOT_FOUND,
            "Sentry is not set up on this Tracklet",
        ));
    };
    let text = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let json_body = text(header::CONTENT_TYPE.as_str())
        .is_some_and(|t| t.split(';').next().map(str::trim) == Some("application/json"));
    if !json_body {
        return Err(say(StatusCode::UNSUPPORTED_MEDIA_TYPE, "JSON only"));
    }
    if text(header::CONTENT_LENGTH.as_str())
        .and_then(|l| l.parse::<usize>().ok())
        .is_some_and(|l| l > MAX_BODY)
    {
        return Err(say(StatusCode::PAYLOAD_TOO_LARGE, "too large"));
    }
    let Some(sent) = text("sentry-app-signature") else {
        return Err(say(StatusCode::UNAUTHORIZED, "not signed"));
    };
    let Some(mut slot) = st.webhooks.slot(Some(address)) else {
        return Err(say(StatusCode::SERVICE_UNAVAILABLE, "busy, try again"));
    };
    let bytes = match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_BODY)).await
    {
        Ok(Ok(b)) => b,
        Ok(Err(_)) => return Err(say(StatusCode::PAYLOAD_TOO_LARGE, "too large")),
        Err(_) => return Err(say(StatusCode::REQUEST_TIMEOUT, "too slow")),
    };
    if !sentry.signs(sent, &bytes) {
        let _ =
            crate::integrations::alerts::note(&st.pg, crate::integrations::alerts::BAD_SIGNATURE)
                .await;
        return Err(say(
            StatusCode::UNAUTHORIZED,
            "the signature does not match",
        ));
    }
    slot.proven();
    let v = serde_json::from_slice(&bytes).map_err(|_| say(StatusCode::BAD_REQUEST, "not JSON"))?;
    Ok((sentry, v))
}

/// What the component sends, checked: the installation, the Sentry issue and its project.
pub(super) struct Asked {
    pub(super) at: Installed,
    pub(super) issue: String,
    pub(super) project: String,
    pub(super) fields: Value,
    pub(super) actor: String,
}

// An axum answer, made once per request: boxing it would buy nothing.
#[allow(clippy::result_large_err)]
pub(super) async fn asked(st: &AppState, v: Value) -> Result<Asked, Response> {
    let installation = v["installationId"].as_str().unwrap_or_default();
    let Some(at) = installed(st, installation).await else {
        return Err(say(
            StatusCode::NOT_FOUND,
            "This Sentry organization is not connected to Tracklet.",
        ));
    };
    if !st.webhooks.allow_hook(at.id.as_bytes()) {
        return Err(say(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests: try again.",
        ));
    }
    let issue = match &v["issueId"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    let project = v["project"]["slug"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if !is_issue_id(&issue) || !is_slug(&project) {
        return Err(say(
            StatusCode::BAD_REQUEST,
            "The Sentry issue is not as expected.",
        ));
    }
    let actor: String = v["actor"]["name"]
        .as_str()
        .unwrap_or("someone")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    Ok(Asked {
        at,
        issue,
        project,
        fields: v["fields"].clone(),
        actor,
    })
}

/// Whether `team` of `ws` took Sentry project `project` (none until an admin chooses).
pub(super) async fn takes(st: &AppState, ws: Uuid, team: Uuid, project: &str) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM team_resources
                        WHERE workspace_id = $1 AND provider = 'sentry' AND team_id = $2
                          AND EXISTS (SELECT 1 FROM unnest(resources) r WHERE lower(r) = lower($3)))",
    )
    .bind(ws)
    .bind(team)
    .bind(project)
    .fetch_one(&st.pg)
    .await
    .unwrap_or(false)
}

pub(super) fn field(fields: &Value, name: &str, max: usize) -> String {
    let v = fields[name].as_str().unwrap_or_default();
    v.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The answer Sentry keeps as its link: the issue's address, the team's key and the number.
pub(super) fn answer(url: String, team_key: &str, number: i64) -> Response {
    Json(json!({
        "webUrl": url,
        "project": team_key,
        "identifier": number.to_string(),
    }))
    .into_response()
}

/// The Sentry issue as Sentry says it is, when it answers in time.
pub(super) async fn read(
    sentry: &Sentry,
    at: &Installed,
    issue: &str,
) -> Option<connectors::sentry::Issue> {
    tokio::time::timeout(ASK_TIMEOUT, sentry.issue(&at.reference(), issue))
        .await
        .ok()?
        .ok()
}
