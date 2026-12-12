//! `GET /oauth/authorize` and what the consent screen does with the request it leads to.
//! Everything is checked before the person is asked; a problem is shown on this server's own
//! page and never redirected, so this server cannot be used to send anyone elsewhere. Only the
//! person's answer goes back to the client, with `iss` (RFC 9207).
//!
//! Owns: `authorize`, `Pending`, `pending`, `approve`, `deny`. Queries: `store`.
//! Not allowed: a code for scopes wider than asked, a workspace the person is not in, or a
//! sign-in limited to another workspace.
use super::clients::{self, Client, Registration};
use super::{allowed_scopes, asked_scopes, metadata, store};
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, Authed, GrantKind, hash_token, new_token};
use crate::throttle::{self, ClientIp};
use axum::{
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use base64::Engine as _;
use serde::Deserialize;
use sync_server::Scopes;
use uuid::Uuid;

/// Minutes a person has to answer.
const REQUEST_MINUTES: i32 = 10;
/// Seconds a code lives.
const CODE_SECONDS: i32 = 60;
/// Authorizations started from one address in ten minutes.
const STARTS: u32 = 60;

#[derive(Deserialize, Default)]
pub struct AuthorizeQuery {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    resource: Option<String>,
}

/// A page of this server's saying why an app cannot connect.
fn problem(status: StatusCode, why: &str) -> Response {
    let why = why
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Cannot connect</title><style>body{{font:15px system-ui,sans-serif;\
         max-width:32rem;margin:15vh auto;padding:0 1rem;color:#222}}\
         @media(prefers-color-scheme:dark){{body{{background:#111;color:#ddd}}}}</style></head>\
         <body><h1>This app cannot connect to Tracklet</h1><p>{why}</p>\
         <p>Close this page and try again from the app.</p></body></html>"
    );
    let mut r = (status, Html(page)).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'",
        ),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn challenge_ok(c: &str) -> bool {
    c.len() == 43
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `GET /oauth/authorize`: check the request, keep it, and send the browser to the consent
/// screen of the web app.
pub async fn authorize(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Query(q): Query<AuthorizeQuery>,
) -> Response {
    match accept(&st, &ip, &q).await {
        Ok(id) => {
            let base = st.cfg.public_url.trim_end_matches('/');
            Redirect::to(&format!("{base}/app/oauth/consent?request={id}")).into_response()
        }
        Err((status, why)) => problem(status, why),
    }
}

/// Check what the app asks and keep it for the person to answer: the id of the request, or
/// what to tell them.
async fn accept(
    st: &AppState,
    ip: &str,
    q: &AuthorizeQuery,
) -> Result<String, (StatusCode, &'static str)> {
    let bad = |why: &'static str| (StatusCode::BAD_REQUEST, why);
    let later = (StatusCode::SERVICE_UNAVAILABLE, "Try again in a moment.");
    if throttle::allow_per(st, &format!("oauth:authorize:{ip}"), STARTS, 600)
        .await
        .is_err()
    {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts: wait a few minutes.",
        ));
    }
    let Some(client_id) = q.client_id.as_deref() else {
        return Err(bad("The app did not say who it is (client_id)."));
    };
    let client = match clients::find(st, client_id, ip).await {
        Ok(c) => c,
        Err(clients::Unknown::NoSuchClient) => {
            return Err(bad("This app is not known to this server."));
        }
        Err(clients::Unknown::Unavailable) => return Err(later),
    };
    let Some(asked_redirect) = q.redirect_uri.as_deref() else {
        return Err(bad("The app did not say where to return (redirect_uri)."));
    };
    if client.redirect_for(asked_redirect).is_none()
        || clients::redirect_ok(asked_redirect).is_err()
    {
        return Err(bad(
            "The app asked to return to an address it did not register.",
        ));
    }
    if q.response_type.as_deref() != Some("code") {
        return Err(bad("The app asked for an unsupported response type."));
    }
    let challenge = q.code_challenge.as_deref().unwrap_or("");
    if q.code_challenge_method.as_deref() != Some("S256") || !challenge_ok(challenge) {
        return Err(bad("The app did not protect the request with PKCE (S256)."));
    }
    let scopes = match asked_scopes(q.scope.as_deref()) {
        Ok(s) => allowed_scopes(client.grant_kind, s),
        Err(why) => return Err(bad(why)),
    };
    if let Some(r) = q.resource.as_deref()
        && !metadata::resource_ok(&st.cfg.public_url, r)
    {
        return Err(bad("The app asked for access to another server."));
    }
    if q.state.as_deref().is_some_and(|s| s.len() > 1_000) {
        return Err(bad("The app's state is too long."));
    }
    let id = new_token("tlq");
    let asked = store::NewRequest {
        id_hash: hash_token(&id),
        client_id: &client.id,
        redirect_uri: asked_redirect,
        code_challenge: challenge,
        scopes: scopes.to_text(),
        state: q.state.as_deref(),
        resource: q.resource.as_deref(),
        minutes: REQUEST_MINUTES,
    };
    if let Err(e) = store::keep_request(&st.pg, asked).await {
        tracing::error!(error = %e, "an authorization could not be kept");
        return Err(later);
    }
    Ok(id)
}

/// An authorization waiting for the person, as the consent screen shows it.
pub struct Pending {
    pub client: Client,
    /// Where the code goes; `None` for an app on this device.
    pub domain: Option<String>,
    /// The metadata document's host, when it is not `domain`.
    pub document_host: Option<String>,
    pub scopes: Scopes,
    redirect_uri: String,
    state: Option<String>,
    code_challenge: String,
}

fn gone() -> ApiError {
    ApiError::not_found("this request has expired: start again from the app")
}

/// The unexpired, unanswered request `id`.
pub async fn pending(st: &AppState, id: &str) -> ApiResult<Pending> {
    let row = store::open_request(&st.pg, &hash_token(id)).await?;
    let (client_id, redirect_uri, code_challenge, scopes, state) = row.ok_or_else(gone)?;
    let client = clients::find(st, &client_id, &client_id)
        .await
        .map_err(|_| gone())?;
    let domain = clients::shown_domain(&redirect_uri);
    let document_host = clients::document_host(&client).filter(|h| Some(h) != domain.as_ref());
    Ok(Pending {
        client,
        domain,
        document_host,
        scopes: Scopes::parse(&scopes),
        redirect_uri,
        state,
        code_challenge,
    })
}

/// Claim request `id` atomically: answered once.
async fn claim(tx: &mut sqlx::PgConnection, id: &str) -> ApiResult<()> {
    if !store::claim_request(tx, &hash_token(id)).await? {
        return Err(gone());
    }
    Ok(())
}

fn answer_url(st: &AppState, p: &Pending, pairs: &[(&str, &str)]) -> String {
    let mut url = url::Url::parse(&p.redirect_uri).expect("checked when the request was kept");
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
        if let Some(s) = &p.state {
            q.append_pair("state", s);
        }
        q.append_pair("iss", st.cfg.public_url.trim_end_matches('/'));
    }
    url.into()
}

/// The person agreed for `workspace`, with `scopes` (no wider than asked): where the browser
/// goes, with a code.
pub async fn approve(
    st: &AppState,
    a: &Authed,
    id: &str,
    workspace: Uuid,
    scopes: Option<Scopes>,
) -> ApiResult<String> {
    if a.kind != "session" {
        return Err(ApiError::forbidden("sign in to connect an app"));
    }
    a.unlimited()?;
    st.ctx_for(a, workspace).await?;
    let p = pending(st, id).await?;
    let scopes = scopes.unwrap_or(p.scopes);
    if !scopes.within(p.scopes) || scopes == Scopes::NONE {
        return Err(ApiError::bad("an app gets no more than it asked for"));
    }
    let scopes = allowed_scopes(p.client.grant_kind, scopes);
    let mut tx = st.pg.begin().await?;
    claim(&mut tx, id).await?;
    let grant = store::grant(
        &mut tx,
        &p.client.id,
        a.account_id,
        workspace,
        p.client.grant_kind.as_str(),
        &scopes.to_text(),
    )
    .await?;
    // Consenting again ends what the earlier consents gave: one set of scopes per grant.
    let families = store::families(&mut tx, grant).await?;
    for f in families {
        store::end_family(&mut tx, f).await?;
    }
    let mut raw = [0u8; 32];
    raw[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    raw[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    let code = format!(
        "tlc_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw)
    );
    let held = store::NewCode {
        code_hash: hash_token(&code),
        grant,
        client_id: &p.client.id,
        redirect_uri: &p.redirect_uri,
        code_challenge: &p.code_challenge,
        family: Uuid::now_v7(),
        seconds: CODE_SECONDS,
    };
    store::keep_code(&mut tx, held).await?;
    tx.commit().await?;
    Ok(answer_url(st, &p, &[("code", &code)]))
}

/// The person said no: where the browser goes.
pub async fn deny(st: &AppState, a: &Authed, id: &str) -> ApiResult<String> {
    if a.kind != "session" {
        return Err(ApiError::forbidden("sign in to answer an app"));
    }
    let p = pending(st, id).await?;
    let mut tx = st.pg.begin().await?;
    claim(&mut tx, id).await?;
    tx.commit().await?;
    Ok(answer_url(st, &p, &[("error", "access_denied")]))
}

/// How the consent screen names who registered the client.
pub fn verified(c: &Client) -> bool {
    c.registration != Registration::Dynamic
}

/// Whether an automation (writes like a key) or an assistant (gated).
pub fn kind_of(c: &Client) -> GrantKind {
    c.grant_kind
}
