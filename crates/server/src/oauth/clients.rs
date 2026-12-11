//! Who may ask for a grant: our own clients (registered by the operator), clients whose id is the
//! address of a Client ID Metadata Document, and clients that registered themselves (RFC 7591).
//! Also the rules for redirect addresses and the domain the consent screen names.
//!
//! Owns: `Client`, `find`, `register_ours`, `list_ours`, `register_dynamic`, `redirect_ok`, `redirect_matches`,
//! `shown_domain`. Table: `oauth_clients`.
//! Not allowed: fetching a document from a private address (whatever `WEBHOOK_ALLOW_PRIVATE`
//! says); a client that names its own grant kind.
use crate::state::{AppState, GrantKind, hash_token, new_token};
use crate::throttle;
use serde::Deserialize;
use std::time::Duration;
use url::{Host, Url};

/// How long a fetched document (or a failure to fetch it) is kept.
const DOCUMENT_HOURS: i32 = 24;
/// Largest metadata document read.
const DOCUMENT_BYTES: usize = 64 * 1024;
/// Documents the server fetches for one asker in an hour: asking costs them nothing, and each
/// new address is a request sent out and a row kept (TRK-285).
const FETCHES: u32 = 20;
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
/// Most redirect addresses one client may list.
const MOST_REDIRECTS: usize = 10;
/// Longest name kept.
const NAME_CHARS: usize = 80;

/// How a client came to be known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    /// Ours: an automation platform registered by whoever runs the server.
    Ours,
    /// A Client ID Metadata Document.
    Metadata,
    /// Registered itself (RFC 7591): nothing about it is verified.
    Dynamic,
}

impl Registration {
    pub fn as_str(self) -> &'static str {
        match self {
            Registration::Ours => "ours",
            Registration::Metadata => "metadata",
            Registration::Dynamic => "dynamic",
        }
    }

    fn stored(s: &str) -> Registration {
        match s {
            "ours" => Registration::Ours,
            "metadata" => Registration::Metadata,
            _ => Registration::Dynamic,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Client {
    pub id: String,
    pub registration: Registration,
    pub name: String,
    pub redirect_uris: Vec<String>,
    pub grant_kind: GrantKind,
    pub secret_hash: Option<Vec<u8>>,
}

impl Client {
    /// A confidential client must prove itself with its secret.
    pub fn confidential(&self) -> bool {
        self.secret_hash.is_some()
    }

    /// Whether `secret` is this client's, compared in constant time.
    pub fn secret_is(&self, secret: Option<&str>) -> bool {
        match (&self.secret_hash, secret) {
            (Some(hash), Some(secret)) => same(hash, &hash_token(secret)),
            (None, _) => true,
            (Some(_), None) => false,
        }
    }

    /// The registered address `asked` matches, if any.
    pub fn redirect_for(&self, asked: &str) -> Option<&str> {
        self.redirect_uris
            .iter()
            .find(|r| redirect_matches(r, asked))
            .map(String::as_str)
    }
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Schemes a private-use redirect address may never have.
const FORBIDDEN_SCHEMES: [&str; 10] = [
    "javascript",
    "data",
    "file",
    "vbscript",
    "blob",
    "about",
    "ftp",
    "ws",
    "wss",
    "filesystem",
];

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Whether `uri` may be a redirect address: `https`, `http` to this device only, or a
/// private-use scheme with a dot (`com.example.app:/cb`); never a fragment or credentials.
pub fn redirect_ok(uri: &str) -> Result<Url, &'static str> {
    if uri.len() > 2_000 {
        return Err("the redirect address is too long");
    }
    let url = Url::parse(uri).map_err(|_| "the redirect address is not an address")?;
    if url.fragment().is_some() {
        return Err("a redirect address may not have a fragment");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("a redirect address may not carry a user name or password");
    }
    match url.scheme() {
        "https" if url.host().is_some() => Ok(url),
        "http" if loopback(&url) => Ok(url),
        "http" | "https" => Err("a redirect address must use https, or http to this device"),
        scheme if FORBIDDEN_SCHEMES.contains(&scheme) => Err("that redirect address is refused"),
        scheme if scheme.contains('.') => Ok(url),
        _ => Err("an app's own redirect scheme must look like com.example.app"),
    }
}

/// Whether `asked` is the registered address `registered`: the same, except that a loopback
/// address may be asked on any port (RFC 8252, 7.3).
pub fn redirect_matches(registered: &str, asked: &str) -> bool {
    if registered == asked {
        return true;
    }
    let (Ok(r), Ok(a)) = (Url::parse(registered), Url::parse(asked)) else {
        return false;
    };
    r.scheme() == "http"
        && a.scheme() == "http"
        && loopback(&r)
        && r.host() == a.host()
        && r.path() == a.path()
        && r.query() == a.query()
        && a.fragment().is_none()
}

/// The domain the consent screen names for a code sent to `redirect`: where the code goes.
/// `None`: an app on this device (loopback or its own scheme).
pub fn shown_domain(redirect: &str) -> Option<String> {
    let url = Url::parse(redirect).ok()?;
    (url.scheme() == "https")
        .then(|| url.host_str().map(str::to_ascii_lowercase))
        .flatten()
}

fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_CHARS)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "Unnamed app".into()
    } else {
        name.into()
    }
}

fn checked_redirects(uris: &[String]) -> Result<Vec<String>, &'static str> {
    if uris.is_empty() || uris.len() > MOST_REDIRECTS {
        return Err("give between one and ten redirect addresses");
    }
    for u in uris {
        redirect_ok(u)?;
    }
    Ok(uris.to_vec())
}

/// A client row: registration, name, redirects, grant kind, secret hash, failed, fresh.
type StoredRow = (
    String,
    String,
    Vec<String>,
    String,
    Option<Vec<u8>>,
    bool,
    bool,
);

async fn stored(st: &AppState, id: &str) -> sqlx::Result<Option<(Client, bool, bool)>> {
    let row: Option<StoredRow> = sqlx::query_as(
        "SELECT registration, name, redirect_uris, grant_kind, secret_hash, failed,
                    coalesce(fetched_at > now() - make_interval(hours => $2), true)
             FROM oauth_clients WHERE client_id = $1",
    )
    .bind(id)
    .bind(DOCUMENT_HOURS)
    .fetch_optional(&st.pg)
    .await?;
    Ok(
        row.map(|(reg, name, redirects, kind, secret, failed, fresh)| {
            let client = Client {
                id: id.to_string(),
                registration: Registration::stored(&reg),
                name,
                redirect_uris: redirects,
                grant_kind: GrantKind::stored(&kind),
                secret_hash: secret,
            };
            (client, failed, fresh)
        }),
    )
}

/// Why a client cannot be used. Every failure to fetch a document reads the same, so the
/// endpoint cannot be used to probe addresses.
#[derive(Debug, PartialEq, Eq)]
pub enum Unknown {
    NoSuchClient,
    Unavailable,
}

/// The client `id`, fetching its metadata document when `id` is an address and the kept copy
/// is older than a day.
pub async fn find(st: &AppState, id: &str, asker: &str) -> Result<Client, Unknown> {
    let kept = stored(st, id).await.map_err(|_| Unknown::Unavailable)?;
    let is_document = id.starts_with("https://");
    match kept {
        Some((client, false, fresh)) if fresh || !is_document => return Ok(client),
        Some((_, true, true)) => return Err(Unknown::NoSuchClient),
        None if !is_document => return Err(Unknown::NoSuchClient),
        _ => {}
    }
    throttle::allow_per(st, &format!("oauth:fetch:{asker}"), FETCHES, 3600)
        .await
        .map_err(|_| Unknown::Unavailable)?;
    let fetched = fetch_document(st, id).await;
    let failed = fetched.is_err();
    let (name, redirects) = fetched.unwrap_or_default();
    sqlx::query(
        "INSERT INTO oauth_clients
             (client_id, registration, name, redirect_uris, grant_kind, fetched_at, failed)
         VALUES ($1, 'metadata', $2, $3, 'assistant', now(), $4)
         ON CONFLICT (client_id) DO UPDATE
         SET name = $2, redirect_uris = $3, fetched_at = now(), failed = $4
         WHERE oauth_clients.registration = 'metadata'",
    )
    .bind(id)
    .bind(&name)
    .bind(&redirects)
    .bind(failed)
    .execute(&st.pg)
    .await
    .map_err(|_| Unknown::Unavailable)?;
    if failed {
        return Err(Unknown::NoSuchClient);
    }
    Ok(Client {
        id: id.to_string(),
        registration: Registration::Metadata,
        name,
        redirect_uris: redirects,
        grant_kind: GrantKind::Assistant,
        secret_hash: None,
    })
}

#[derive(Deserialize)]
struct Document {
    client_id: String,
    #[serde(default)]
    client_name: Option<String>,
    redirect_uris: Vec<String>,
    #[serde(default)]
    token_endpoint_auth_method: Option<String>,
}

/// Whether `id` names this server, which is never a client.
fn ours(st: &AppState, id: &Url) -> bool {
    Url::parse(&st.cfg.public_url)
        .ok()
        .is_some_and(|p| p.host_str() == id.host_str())
}

/// Fetch and check the metadata document at `id`: its name and redirect addresses.
async fn fetch_document(st: &AppState, id: &str) -> Result<(String, Vec<String>), ()> {
    let url = Url::parse(id).map_err(|_| ())?;
    if url.fragment().is_some() || url.path() == "/" || ours(st, &url) {
        return Err(());
    }
    let (client, url) =
        crate::outgoing::pinned_client(id, st.cfg.oauth_fetch_private, FETCH_TIMEOUT)
            .await
            .map_err(|_| ())?;
    let mut answer = client
        .get(url)
        .header("accept", "application/json")
        .header("user-agent", "Tracklet-OAuth")
        .send()
        .await
        .map_err(|_| ())?;
    if !answer.status().is_success() {
        return Err(());
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|_| ())? {
        if body.len() + chunk.len() > DOCUMENT_BYTES {
            return Err(());
        }
        body.extend_from_slice(&chunk);
    }
    check_document(id, &body)
}

/// The name and redirect addresses of the metadata document `body` fetched from `id`.
fn check_document(id: &str, body: &[u8]) -> Result<(String, Vec<String>), ()> {
    let doc: Document = serde_json::from_slice(body).map_err(|_| ())?;
    // Byte for byte: the document must say it is the client at this address.
    let public = doc
        .token_endpoint_auth_method
        .as_deref()
        .is_none_or(|m| m == "none");
    if doc.client_id != id || !public {
        return Err(());
    }
    let redirects = checked_redirects(&doc.redirect_uris).map_err(|_| ())?;
    let name = doc
        .client_name
        .unwrap_or_else(|| url_host(id).unwrap_or_default());
    Ok((clean_name(&name), redirects))
}

fn url_host(id: &str) -> Option<String> {
    Url::parse(id).ok()?.host_str().map(str::to_string)
}

/// The host of a metadata document's address, shown beside the redirect's domain.
pub fn document_host(client: &Client) -> Option<String> {
    (client.registration == Registration::Metadata)
        .then(|| url_host(&client.id))
        .flatten()
}

/// What a client registering itself sends (RFC 7591).
#[derive(Deserialize)]
pub struct DynamicRequest {
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub client_name: Option<String>,
    #[serde(default)]
    pub token_endpoint_auth_method: Option<String>,
}

/// Register a public client that asked for itself: always an assistant.
pub async fn register_dynamic(
    st: &AppState,
    asked: &DynamicRequest,
) -> Result<Client, &'static str> {
    if asked
        .token_endpoint_auth_method
        .as_deref()
        .is_some_and(|m| m != "none")
    {
        return Err("only public clients (token_endpoint_auth_method none) may register");
    }
    let redirects = checked_redirects(&asked.redirect_uris)?;
    let name = clean_name(asked.client_name.as_deref().unwrap_or(""));
    let id = new_token("tldc");
    sqlx::query(
        "INSERT INTO oauth_clients (client_id, registration, name, redirect_uris, grant_kind)
         VALUES ($1, 'dynamic', $2, $3, 'assistant')",
    )
    .bind(&id)
    .bind(&name)
    .bind(&redirects)
    .execute(&st.pg)
    .await
    .map_err(|_| "the client could not be registered")?;
    Ok(Client {
        id,
        registration: Registration::Dynamic,
        name,
        redirect_uris: redirects,
        grant_kind: GrantKind::Assistant,
        secret_hash: None,
    })
}

/// Register one of our automation platforms: its id and secret (shown once).
pub async fn register_ours(
    st: &AppState,
    name: &str,
    redirects: &[String],
) -> anyhow::Result<(String, String)> {
    let redirects = checked_redirects(redirects).map_err(anyhow::Error::msg)?;
    let id = new_token("tlac");
    let secret = new_token("tlas");
    sqlx::query(
        "INSERT INTO oauth_clients
             (client_id, registration, name, redirect_uris, grant_kind, secret_hash)
         VALUES ($1, 'ours', $2, $3, 'automation', $4)",
    )
    .bind(&id)
    .bind(clean_name(name))
    .bind(&redirects)
    .bind(hash_token(&secret))
    .execute(&st.pg)
    .await?;
    Ok((id, secret))
}

/// One line per client of ours: id, name, redirect addresses. Never a secret.
pub async fn list_ours(st: &AppState) -> anyhow::Result<Vec<String>> {
    let rows: Vec<(String, String, Vec<String>)> = sqlx::query_as(
        "SELECT client_id, name, redirect_uris FROM oauth_clients
         WHERE registration = 'ours' ORDER BY created_at",
    )
    .fetch_all(&st.pg)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, redirects)| format!("{id}\t{name}\t{}", redirects.join(" ")))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_addresses_are_https_this_device_or_an_apps_own_scheme() {
        for good in [
            "https://claude.ai/api/mcp/auth_callback",
            "http://127.0.0.1:33418/callback",
            "http://localhost/cb",
            "http://[::1]:9/cb",
            "com.example.app:/oauth",
            "cursor.app://anysphere.cursor-retrieval/oauth/callback",
        ] {
            assert!(redirect_ok(good).is_ok(), "{good}");
        }
        for bad in [
            "http://example.com/cb",
            "https://example.com/cb#x",
            "https://u:p@example.com/cb",
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            "myapp://cb",
            "not an address",
        ] {
            assert!(redirect_ok(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_loopback_addresses_match_on_another_port() {
        assert!(redirect_matches(
            "https://a.example/cb",
            "https://a.example/cb"
        ));
        assert!(!redirect_matches(
            "https://a.example/cb",
            "https://a.example/cb2"
        ));
        assert!(!redirect_matches(
            "https://a.example/cb",
            "https://a.example:8443/cb"
        ));
        assert!(redirect_matches(
            "http://127.0.0.1/cb",
            "http://127.0.0.1:5555/cb"
        ));
        assert!(!redirect_matches(
            "http://127.0.0.1/cb",
            "http://127.0.0.1:5555/other"
        ));
        assert!(!redirect_matches(
            "http://127.0.0.1/cb",
            "http://localhost:5555/cb"
        ));
    }

    #[test]
    fn the_domain_shown_is_where_the_code_goes() {
        assert_eq!(
            shown_domain("https://Evil.Example/cb").as_deref(),
            Some("evil.example")
        );
        assert_eq!(shown_domain("http://127.0.0.1:4000/cb"), None);
        assert_eq!(shown_domain("com.example.app:/cb"), None);
    }

    #[test]
    fn a_document_must_name_itself_and_be_public() {
        let id = "https://app.example/oauth/client.json";
        let doc = |j: serde_json::Value| check_document(id, j.to_string().as_bytes());
        let good = doc(serde_json::json!({
            "client_id": id, "client_name": "App\u{0007} name",
            "redirect_uris": ["https://app.example/cb"],
        }));
        assert_eq!(
            good,
            Ok((
                "App name".to_string(),
                vec!["https://app.example/cb".to_string()]
            ))
        );
        let unnamed =
            doc(serde_json::json!({"client_id": id, "redirect_uris": ["http://127.0.0.1/cb"]}));
        assert_eq!(unnamed.unwrap().0, "app.example");
        for bad in [
            serde_json::json!({"client_id": "https://other.example/c.json", "redirect_uris": ["https://a.example/cb"]}),
            serde_json::json!({"client_id": format!("{id}/"), "redirect_uris": ["https://a.example/cb"]}),
            serde_json::json!({"client_id": id, "redirect_uris": []}),
            serde_json::json!({"client_id": id, "redirect_uris": ["javascript:x"]}),
            serde_json::json!({"client_id": id, "redirect_uris": ["https://a.example/cb"],
                "token_endpoint_auth_method": "private_key_jwt"}),
        ] {
            assert!(doc(bad.clone()).is_err(), "{bad}");
        }
        assert!(check_document(id, b"not json").is_err());
    }

    #[test]
    fn secrets_compare_whole() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"ab"));
    }
}
