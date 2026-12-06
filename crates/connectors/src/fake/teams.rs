//! A stand-in for Microsoft's side of Teams, in memory: the Bot Connector's OpenID metadata and
//! signing keys, Microsoft's token address (the bot's client credentials, and Sign in with
//! Microsoft's code), and the Bot Connector calls Tracklet makes (a team's channels, a post), each
//! recorded. It signs Bot Connector tokens as Microsoft does, for tests to send to the server,
//! and can sign them wrongly.
//!
//! Owns: `FakeTeams`, `APP_ID`, `APP_SECRET`, `BOT_TENANT`.
//! Not allowed: use outside tests and local trials.
use crate::teams::{ISSUER, identity};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};
use axum::extract::{Form, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

/// The bot's app id, as the server is given it.
pub const APP_ID: &str = "0000a11d-0000-4000-8000-000000000001";
pub const APP_SECRET: &str = "fake-teams-secret";
/// The operator's tenant, where the bot is registered.
pub const BOT_TENANT: &str = "0000b07a-0000-4000-8000-000000000002";
const KID: &str = "fake-key-1";

struct FakeState {
    url: String,
    key: RsaKeyPair,
    endorsements: Vec<String>,
    key_reads: usize,
    next: u64,
    /// Live bot tokens.
    tokens: Vec<String>,
    /// Sign-in codes: (tenant, user, sign-in name, nonce, challenge).
    codes: HashMap<String, (String, String, String, String, String)>,
    /// Channels by team, as the Bot Connector lists them.
    channels: HashMap<String, Vec<Value>>,
    /// Posts: the conversation and the activity.
    posts: Vec<(String, Value)>,
    /// What a post answers instead, when set.
    post_status: Option<u16>,
}

type Shared = Arc<Mutex<FakeState>>;

pub struct FakeTeams {
    state: Shared,
    pub url: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for FakeTeams {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A JWT of `header` and `claims` signed by `key`.
fn signed(key: &RsaKeyPair, header: &Value, claims: &Value) -> String {
    let input = format!(
        "{}.{}",
        b64(header.to_string().as_bytes()),
        b64(claims.to_string().as_bytes())
    );
    let mut sig = vec![0; key.public_modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        input.as_bytes(),
        &mut sig,
    )
    .expect("signing");
    format!("{input}.{}", b64(&sig))
}

impl FakeTeams {
    pub async fn start() -> anyhow::Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let key = RsaKeyPair::generate(KeySize::Rsa2048).map_err(|_| anyhow::anyhow!("no key"))?;
        let state: Shared = Arc::new(Mutex::new(FakeState {
            url: url.clone(),
            key,
            endorsements: vec!["msteams".into()],
            key_reads: 0,
            next: 0,
            tokens: vec![],
            codes: HashMap::new(),
            channels: HashMap::new(),
            posts: vec![],
            post_status: None,
        }));
        let app = Router::new()
            .route("/botframework/openid", get(openid))
            .route("/botframework/keys", get(keys))
            .route("/login/{tenant}/oauth2/v2.0/token", post(token))
            .route("/connector/v3/teams/{team}/conversations", get(channels))
            .route(
                "/connector/v3/conversations/{conversation}/activities",
                post(activity),
            )
            .with_state(state.clone());
        let server = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!(error = %e, "the fake Teams stopped");
            }
        });
        Ok(Self { state, url, server })
    }

    /// Where the server signs in and asks the bot's token.
    pub fn login_url(&self) -> String {
        format!("{}/login", self.url)
    }

    /// The Bot Connector's OpenID metadata.
    pub fn openid_url(&self) -> String {
        format!("{}/botframework/openid", self.url)
    }

    /// The `serviceUrl` Teams' activities carry.
    pub fn service_url(&self) -> String {
        format!("{}/connector/", self.url)
    }

    /// Claims of a good Bot Connector token for an activity from `service_url()`.
    pub fn claims(&self) -> Value {
        json!({
            "iss": ISSUER,
            "aud": APP_ID,
            "nbf": now() - 10,
            "exp": now() + 3600,
            "serviceurl": self.service_url(),
        })
    }

    /// A token of `claims`, signed by the Bot Connector's key.
    pub fn sign(&self, claims: &Value) -> String {
        let s = self.state.lock();
        signed(
            &s.key,
            &json!({"alg": "RS256", "kid": KID, "typ": "JWT"}),
            claims,
        )
    }

    /// A token of `claims` naming the Bot Connector's key, signed by another.
    pub fn sign_as_stranger(&self, claims: &Value) -> String {
        let other = RsaKeyPair::generate(KeySize::Rsa2048).expect("a key");
        signed(
            &other,
            &json!({"alg": "RS256", "kid": KID, "typ": "JWT"}),
            claims,
        )
    }

    /// A token with `header` as it is (another algorithm, another key id).
    pub fn sign_with_header(&self, header: &Value, claims: &Value) -> String {
        signed(&self.state.lock().key, header, claims)
    }

    /// What the key is endorsed for.
    pub fn endorse(&self, channels: &[&str]) {
        self.state.lock().endorsements = channels.iter().map(|c| c.to_string()).collect();
    }

    pub fn key_reads(&self) -> usize {
        self.state.lock().key_reads
    }

    /// How many bot tokens were handed out.
    pub fn bot_tokens(&self) -> usize {
        self.state.lock().tokens.len()
    }

    /// Forget every bot token handed out, as if they had expired early.
    pub fn expire_bot_tokens(&self) {
        self.state.lock().tokens.clear();
    }

    /// A sign-in code for user `user` of `tenant`, for the sign-in begun at `authorize_url`.
    pub fn code_for(&self, tenant: &str, user: &str, upn: &str, authorize_url: &str) -> String {
        let url = url::Url::parse(authorize_url).expect("an address");
        let param = |k: &str| {
            url.query_pairs()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default()
        };
        let mut s = self.state.lock();
        s.next += 1;
        let code = format!("code-{}", s.next);
        s.codes.insert(
            code.clone(),
            (
                tenant.into(),
                user.into(),
                upn.into(),
                param("nonce"),
                param("code_challenge"),
            ),
        );
        code
    }

    /// A channel of `team`; `kind`: `standard`, `private` or `shared`; no name: General.
    pub fn channel(&self, team: &str, id: &str, name: Option<&str>, kind: &str) {
        let mut ch = json!({"id": id, "membershipType": kind});
        if let Some(n) = name {
            ch["name"] = json!(n);
        }
        self.state
            .lock()
            .channels
            .entry(team.into())
            .or_default()
            .push(ch);
    }

    /// Every post taken: the conversation and the activity.
    pub fn posts(&self) -> Vec<(String, Value)> {
        self.state.lock().posts.clone()
    }

    /// Make posts answer `status` (or work again, with `None`).
    pub fn fail_posts(&self, status: Option<u16>) {
        self.state.lock().post_status = status;
    }
}

async fn openid(State(s): State<Shared>) -> Json<Value> {
    let url = s.lock().url.clone();
    Json(json!({ "issuer": ISSUER, "jwks_uri": format!("{url}/botframework/keys") }))
}

async fn keys(State(s): State<Shared>) -> Json<Value> {
    let mut s = s.lock();
    s.key_reads += 1;
    let (n, e) = rsa_parts(s.key.public_key().as_ref());
    Json(json!({ "keys": [{
        "kty": "RSA", "use": "sig", "kid": KID,
        "n": b64(&n),
        "e": b64(&e),
        "endorsements": s.endorsements,
    }]}))
}

/// The modulus and exponent of a PKCS#1 `RSAPublicKey` (DER: a sequence of two integers),
/// without leading zeros.
fn rsa_parts(der: &[u8]) -> (Vec<u8>, Vec<u8>) {
    // One DER element at `at`: its tag, and its contents' range.
    fn element(der: &[u8], at: usize) -> (u8, usize, usize) {
        let tag = der[at];
        let first = der[at + 1];
        if first < 0x80 {
            return (tag, at + 2, at + 2 + first as usize);
        }
        let n = (first & 0x7f) as usize;
        let len = der[at + 2..at + 2 + n]
            .iter()
            .fold(0usize, |l, b| (l << 8) | *b as usize);
        (tag, at + 2 + n, at + 2 + n + len)
    }
    let (seq, start, _) = element(der, 0);
    assert_eq!(seq, 0x30, "a sequence");
    let (t1, n0, n1) = element(der, start);
    let (t2, e0, e1) = element(der, n1);
    assert_eq!((t1, t2), (0x02, 0x02), "two integers");
    let strip = |b: &[u8]| {
        let first = b.iter().position(|x| *x != 0).unwrap_or(b.len() - 1);
        b[first..].to_vec()
    };
    (strip(&der[n0..n1]), strip(&der[e0..e1]))
}

async fn token(
    State(s): State<Shared>,
    Path(tenant): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let field = |k: &str| form.get(k).map(String::as_str).unwrap_or_default();
    if field("client_id") != APP_ID || field("client_secret") != APP_SECRET {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid_client"})),
        )
            .into_response();
    }
    let mut s = s.lock();
    match field("grant_type") {
        "client_credentials"
            if tenant == BOT_TENANT
                && field("scope") == "https://api.botframework.com/.default" =>
        {
            s.next += 1;
            let token = format!("fake-bot-token-{}", s.next);
            s.tokens.push(token.clone());
            Json(json!({"token_type": "Bearer", "expires_in": 3599, "access_token": token}))
                .into_response()
        }
        "authorization_code" if tenant == "organizations" => {
            let Some((tid, oid, upn, nonce, challenge)) = s.codes.remove(field("code")) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error": "invalid_grant"})),
                )
                    .into_response();
            };
            if identity::challenge_of(field("code_verifier")) != challenge {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error": "invalid_grant"})),
                )
                    .into_response();
            }
            let claims = json!({
                "iss": format!("{}/login/{tid}/v2.0", s.url),
                "aud": APP_ID, "tid": tid, "oid": oid, "nonce": nonce,
                "exp": now() + 3600, "name": "Ada Admin", "preferred_username": upn,
            });
            let id_token = format!("x.{}.y", b64(claims.to_string().as_bytes()));
            Json(json!({"token_type": "Bearer", "id_token": id_token, "access_token": "dropped"}))
                .into_response()
        }
        _ => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "unsupported_grant_type"})),
        )
            .into_response(),
    }
}

fn authorized(s: &FakeState, headers: &HeaderMap) -> bool {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| s.tokens.iter().any(|k| k == t))
}

async fn channels(
    State(s): State<Shared>,
    Path(team): Path<String>,
    headers: HeaderMap,
) -> Response {
    let s = s.lock();
    if !authorized(&s, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match s.channels.get(&team) {
        Some(list) => Json(json!({ "conversations": list })).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn activity(
    State(s): State<Shared>,
    Path(conversation): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let mut s = s.lock();
    if !authorized(&s, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Some(status) = s.post_status {
        return StatusCode::from_u16(status)
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
            .into_response();
    }
    s.posts.push((conversation, body));
    Json(json!({ "id": format!("1:{}", s.posts.len()) })).into_response()
}
