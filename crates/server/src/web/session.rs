//! Browser sign-in: the session lives in an `HttpOnly` cookie the page's scripts cannot read.
//!
//! A cookie is sent by the browser on its own, so every request that changes something must also
//! prove it comes from the app: the `x-tracklet-web` header (a cross-site form cannot set it, and
//! the web API answers no CORS preflight) and, when the browser says where the request comes
//! from, an `Origin` that is this server.
//! Owns: the `/api/web/auth/*` and `/api/web/session` routes, `WebAuth`.
//! Depends on: `signin` (codes, links, limits) and `auth` (accounts, sessions).
use super::common::{Done, ErrorBody};
use crate::auth::{APP_TOKEN, BROWSER_SESSION, account_for_email, create_session, normalize_email};
use crate::throttle::ClientIp;
use crate::{error::*, signin, state::*};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, header, request::Parts},
    response::AppendHeaders,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct AuthOptions {
    /// The development sign-in (no email) is on.
    pub dev_sign_in: bool,
    /// Codes mailed to browsers and phones are six digits. Absent from older servers, which
    /// mail letters too.
    pub digit_codes: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct EmailRequest {
    pub email: String,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

/// An installed app that asks for a sign-in mail, so that the mail opens it.
#[derive(Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NativeApp {
    Ios,
    Android,
}

#[derive(Deserialize, ToSchema)]
pub struct CodeMailRequest {
    pub email: String,
    /// Absent from the browser app.
    #[serde(default)]
    pub app: Option<NativeApp>,
}

#[derive(Deserialize, ToSchema)]
pub struct CodeRequest {
    pub email: String,
    pub code: String,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

/// The secret of a mailed sign-in link.
#[derive(Deserialize, ToSchema)]
pub struct LinkRequest {
    pub token: String,
    /// The name of an installed app's device, which is then answered with a token.
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct LinkOwner {
    pub email: String,
}

#[derive(Serialize, ToSchema)]
pub struct Account {
    pub id: Uuid,
    pub email: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
pub struct WorkspaceRef {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
pub struct SessionInfo {
    pub account: Account,
    pub workspaces: Vec<WorkspaceRef>,
    /// The session of an installed app, to send as `Authorization: Bearer`. Only in the answer
    /// that starts it; a browser gets a cookie instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

const COOKIE: &str = "tl_session";
/// Matches the lifetime of a session row.
const MAX_AGE: u32 = 90 * 24 * 60 * 60;
/// The longest device name kept.
const DEVICE_NAME_MAX: usize = 80;
/// The header every writing request of the app carries.
pub const APP_HEADER: &str = "x-tracklet-web";

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(auth_options))
        .routes(routes!(request_code))
        .routes(routes!(verify_code))
        .routes(routes!(dev_sign_in))
        .routes(routes!(peek_link))
        .routes(routes!(follow_link))
        .routes(routes!(sign_out))
        .routes(routes!(session))
}

/// A signed-in browser.
pub struct WebAuth(pub Authed);

impl FromRequestParts<AppState> for WebAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let token = presented(&parts.method, &parts.headers, &st.cfg.public_url)?;
        let authed = st.authenticate(&token).await?;
        // A personal or agent token has no business in a browser cookie.
        if authed.kind != "session" {
            return Err(ApiError::unauthorized());
        }
        Ok(WebAuth(authed))
    }
}

/// Proof that a writing request was made by the app's own page.
pub(super) struct FromApp;

impl FromRequestParts<AppState> for FromApp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        same_site(&parts.headers, &st.cfg.public_url)?;
        Ok(FromApp)
    }
}

/// `host[:port]` of a URL such as an `Origin` header.
fn authority(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    Some(rest.split('/').next().unwrap_or(rest))
}

fn same_site(headers: &HeaderMap, public_url: &str) -> ApiResult<()> {
    let refused = || ApiError::forbidden("request did not come from the web app");
    if !headers.contains_key(APP_HEADER) {
        return Err(refused());
    }
    let Some(origin) = headers.get(header::ORIGIN) else {
        return Ok(());
    };
    let from = origin
        .to_str()
        .ok()
        .and_then(authority)
        .ok_or_else(refused)?;
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    if Some(from) == host || Some(from) == authority(public_url) {
        return Ok(());
    }
    Err(refused())
}

pub(super) fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == COOKIE && !value.is_empty())
        .map(|(_, value)| value.to_string())
}

/// The session a web request comes with. An installed app sends it as a bearer token, which
/// nothing sends on its own; a cookie is, so a write with one also needs proof of where it is from.
pub(crate) fn presented(
    method: &Method,
    headers: &HeaderMap,
    public_url: &str,
) -> ApiResult<String> {
    if let Some(token) = bearer(headers) {
        return Ok(token);
    }
    if !matches!(*method, Method::GET | Method::HEAD) {
        same_site(headers, public_url)?;
    }
    cookie(headers).ok_or_else(ApiError::unauthorized)
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|token| {
            token
                .split_once('_')
                .is_some_and(|(kind, _)| kind == APP_TOKEN)
        })
        .map(str::to_string)
}

/// The device an installed app names, when the request is an installed app's. A browser sends
/// where it comes from with every such request, and is never given a token its scripts could read.
fn native_device(headers: &HeaderMap, device: Option<&str>) -> Option<String> {
    if headers.contains_key(header::ORIGIN) {
        return None;
    }
    let name: String = device?
        .chars()
        .filter(|c| !c.is_control())
        .take(DEVICE_NAME_MAX)
        .collect();
    let name = name.trim();
    // The browser's own name is not a device's.
    (!name.is_empty() && name != BROWSER_SESSION).then(|| name.to_string())
}

/// The `Set-Cookie` value holding `token`, or clearing the cookie when there is none.
pub(super) fn set_cookie(st: &AppState, token: Option<&str>) -> ApiResult<HeaderValue> {
    let secure = if st.cfg.public_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let (value, age) = match token {
        Some(t) => (t, MAX_AGE),
        None => ("", 0),
    };
    HeaderValue::from_str(&format!(
        "{COOKIE}={value}; Path=/api/web; HttpOnly; SameSite=Lax; Max-Age={age}{secure}"
    ))
    .map_err(ApiError::internal)
}

/// An answer that may also set or clear the session cookie.
pub(super) type WithCookie<T> = (AppendHeaders<Vec<(HeaderName, HeaderValue)>>, Json<T>);

/// Start a session for `email`: a token for the installed app on `device`, a cookie otherwise.
async fn signed_in(
    st: &AppState,
    email: &str,
    device: Option<String>,
) -> ApiResult<WithCookie<SessionInfo>> {
    let (account, _) = account_for_email(st, email).await?;
    let token = create_session(st, account, device.as_deref()).await?;
    let limit = crate::review::session_limit(st, account).await?;
    let mut info = session_info(st, account, limit).await?;
    let mut headers = vec![];
    if device.is_some() {
        info.token = Some(token);
    } else {
        headers.push((header::SET_COOKIE, set_cookie(st, Some(&token))?));
    }
    Ok((AppendHeaders(headers), Json(info)))
}

/// Who is signed in and the workspaces open to them: only `limit` when the sign-in has one.
async fn session_info(st: &AppState, account: Uuid, limit: Option<Uuid>) -> ApiResult<SessionInfo> {
    let acc = sqlx::query!(
        "SELECT id, email, name FROM accounts WHERE id = $1",
        account
    )
    .fetch_one(&st.pg)
    .await?;
    let workspaces = sqlx::query!(
        r#"SELECT w.workspace_id AS "workspace_id!", w.slug AS "slug!", w.name AS "name!" FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id WHERE m.account_id = $1 AND w.deleting_at IS NULL AND ($2::uuid IS NULL OR w.workspace_id = $2) ORDER BY w.name"#,
        account,
        limit
    )
    .fetch_all(&st.pg)
    .await?;
    Ok(SessionInfo {
        account: Account {
            id: acc.id,
            email: acc.email,
            name: acc.name,
        },
        workspaces: workspaces
            .into_iter()
            .map(|w| WorkspaceRef {
                id: w.workspace_id,
                slug: w.slug,
                name: w.name,
            })
            .collect(),
        token: None,
    })
}

/// How this server lets people sign in.
#[utoipa::path(get, path = "/auth/options", operation_id = "authOptions",
    responses((status = 200, body = AuthOptions)))]
async fn auth_options(State(st): State<AppState>) -> Json<AuthOptions> {
    Json(AuthOptions {
        dev_sign_in: st.cfg.dev_auth,
        digit_codes: true,
    })
}

/// Mail a sign-in code. Answers the same whether or not the address has an account.
#[utoipa::path(post, path = "/auth/email", operation_id = "requestCode",
    request_body = CodeMailRequest,
    responses((status = 200, body = Done), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn request_code(
    State(st): State<AppState>,
    _: FromApp,
    ip: ClientIp,
    headers: HeaderMap,
    Json(b): Json<CodeMailRequest>,
) -> ApiResult<Json<Done>> {
    // The mail speaks to whichever app asked, and its link leads back there.
    let client = match b.app {
        Some(NativeApp::Ios) => "ios",
        Some(NativeApp::Android) => "android",
        None => "web",
    };
    let body = signin::EmailBody {
        email: b.email,
        client: Some(client.into()),
    };
    let Json(_) = signin::request_link(State(st), ip, headers, Json(body)).await?;
    Ok(Json(Done { done: true }))
}

/// Redeem a mailed code and start a session.
#[utoipa::path(post, path = "/auth/verify", operation_id = "verifyCode",
    request_body = CodeRequest,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn verify_code(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<CodeRequest>,
) -> ApiResult<WithCookie<SessionInfo>> {
    let device = native_device(&headers, b.device.as_deref());
    let body = signin::VerifyBody {
        token: None,
        email: Some(b.email),
        code: Some(b.code),
    };
    let email = signin::redeem(&st, &ip, body).await?;
    signed_in(&st, &email, device).await
}

/// Whose sign-in link this is, without using it up: the page asks before it signs in.
#[utoipa::path(post, path = "/auth/peek", operation_id = "peekLink",
    request_body = LinkRequest,
    responses((status = 200, body = LinkOwner), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn peek_link(
    State(st): State<AppState>,
    _: FromApp,
    ip: ClientIp,
    Json(b): Json<LinkRequest>,
) -> ApiResult<Json<LinkOwner>> {
    let body = signin::PeekBody { token: b.token };
    let Json(found) = signin::peek(State(st), ip, Json(body)).await?;
    let email = found["email"].as_str().unwrap_or_default().to_string();
    Ok(Json(LinkOwner { email }))
}

/// Redeem a mailed sign-in link and start a session.
#[utoipa::path(post, path = "/auth/link", operation_id = "followLink",
    request_body = LinkRequest,
    responses((status = 200, body = SessionInfo), (status = 400, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn follow_link(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Json(b): Json<LinkRequest>,
) -> ApiResult<WithCookie<SessionInfo>> {
    let device = native_device(&headers, b.device.as_deref());
    let body = signin::VerifyBody {
        token: Some(b.token),
        email: None,
        code: None,
    };
    let email = signin::redeem(&st, &ip, body).await?;
    signed_in(&st, &email, device).await
}

/// Development shortcut (`DEV_AUTH=1`): sign in without email.
#[utoipa::path(post, path = "/auth/dev", operation_id = "devSignIn",
    request_body = EmailRequest,
    responses((status = 200, body = SessionInfo), (status = 403, body = ErrorBody)))]
async fn dev_sign_in(
    State(st): State<AppState>,
    _: FromApp,
    headers: HeaderMap,
    Json(b): Json<EmailRequest>,
) -> ApiResult<WithCookie<SessionInfo>> {
    let device = native_device(&headers, b.device.as_deref());
    if !st.cfg.dev_auth {
        return Err(ApiError::forbidden("dev login is disabled"));
    }
    let email = normalize_email(&b.email).ok_or_else(|| ApiError::bad("invalid email"))?;
    signed_in(&st, &email, device).await
}

/// End this browser's session.
#[utoipa::path(post, path = "/auth/sign-out", operation_id = "signOut",
    responses((status = 200, body = Done), (status = 401, body = ErrorBody)))]
async fn sign_out(State(st): State<AppState>, WebAuth(a): WebAuth) -> ApiResult<WithCookie<Done>> {
    signin::end_session(&st, &a).await?;
    let cookie = set_cookie(&st, None)?;
    Ok((
        AppendHeaders(vec![(header::SET_COOKIE, cookie)]),
        Json(Done { done: true }),
    ))
}

/// Who is signed in, and where they may go.
#[utoipa::path(get, path = "/session", operation_id = "getSession",
    responses((status = 200, body = SessionInfo), (status = 401, body = ErrorBody)))]
async fn session(State(st): State<AppState>, WebAuth(a): WebAuth) -> ApiResult<Json<SessionInfo>> {
    let info = session_info(&st, a.account_id, a.workspace_lock).await?;
    Ok(Json(info))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (name, value) in pairs {
            h.append(
                header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                value.parse().unwrap(),
            );
        }
        h
    }

    #[test]
    fn writes_need_the_app_header_and_our_own_origin() {
        let public = "https://tracklet.example";
        let ok = |h: &[(&str, &str)]| same_site(&headers(h), public).is_ok();
        assert!(!ok(&[]));
        assert!(ok(&[(APP_HEADER, "1")]));
        assert!(ok(&[(APP_HEADER, "1"), ("origin", public)]));
        assert!(ok(&[
            (APP_HEADER, "1"),
            ("origin", "http://localhost:5173"),
            ("host", "localhost:5173")
        ]));
        assert!(!ok(&[
            (APP_HEADER, "1"),
            ("origin", "https://evil.example"),
            ("host", "tracklet.example")
        ]));
        assert!(!ok(&[(APP_HEADER, "1"), ("origin", "null")]));
        assert!(!ok(&[("origin", public)]));
    }

    #[test]
    fn the_session_cookie_is_found_among_others() {
        let h = headers(&[("cookie", "a=1; tl_session=sess_x; b=2")]);
        assert_eq!(cookie(&h).as_deref(), Some("sess_x"));
        assert_eq!(cookie(&headers(&[("cookie", "tl_session=")])), None);
        assert_eq!(cookie(&headers(&[("cookie", "xtl_session=y")])), None);
    }
}
