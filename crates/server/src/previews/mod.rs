//! Link previews (TRK-183): the title, author and thumbnail of a link to an allow-listed provider
//! (`providers`), asked of that provider by oEmbed and kept a day per workspace.
//!
//! The link itself is never fetched: only the provider's fixed endpoint is, with the link as a
//! parameter, through the same guard as outgoing webhooks (public addresses only, checked after the
//! name resolves, no redirect, no proxy), with a short timeout and a small answer. Only plain text
//! is kept of the answer; its `html` (a player) is dropped. Thumbnails are fetched by the server
//! too, from the provider's own image hosts only, so a person's address reaches no provider.
//! Kept per workspace, so one workspace learns nothing of what another opened.
//! Owns: `look_up`, `thumbnail`, `image_response`, table `link_previews`.
//! Entry points: `web::previews` (the web app), `link_previews` (the desktop app).
//! Not allowed: fetching anything but a provider's endpoint or its thumbnail hosts.
pub mod providers;

use crate::{error::*, outgoing::send::pinned_client, state::AppState, throttle};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use providers::{Kind, Provider};
use sha2::{Digest, Sha256};
use std::time::Duration;
use url::Url;
use uuid::Uuid;

/// How long a provider gets to answer.
const TIMEOUT: Duration = Duration::from_secs(5);
/// The largest oEmbed answer read.
const MAX_ANSWER: usize = 64 * 1024;
/// The largest thumbnail passed on.
const MAX_THUMBNAIL: usize = 2 * 1024 * 1024;
/// Image types passed on (no SVG: it can carry scripts).
const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];
/// Longest title or author kept, in characters.
const MAX_TEXT: usize = 200;
/// How long a preview is kept, and a link the provider had no preview for.
const KEEP_SECS: f64 = 24.0 * 3600.0;
const KEEP_MISSING_SECS: f64 = 3600.0;
/// Provider requests per person, and per workspace, in an hour (what the cache already holds is
/// not counted).
const ASKS_PER_PERSON: u32 = 60;
const ASKS_PER_WORKSPACE: u32 = 300;
/// Thumbnails per person in an hour.
const THUMBNAILS_PER_PERSON: u32 = 600;

/// What clients show of a link.
#[derive(Clone, Debug, serde::Serialize, utoipa::ToSchema)]
pub struct Preview {
    /// Names the thumbnail (`…/link-previews/{id}/thumbnail`).
    pub id: Uuid,
    /// `figma`, `loom`, `youtube`, `vimeo` or `miro`.
    pub provider: String,
    /// The provider as shown to people.
    pub provider_name: String,
    pub kind: Kind,
    pub title: Option<String>,
    pub author: Option<String>,
    /// Whether the thumbnail route has an image.
    pub has_thumbnail: bool,
}

/// The fields of an oEmbed answer that are kept.
#[derive(serde::Deserialize)]
struct OEmbed {
    title: Option<String>,
    author_name: Option<String>,
    thumbnail_url: Option<String>,
}

/// A row of `link_previews`.
struct Row {
    id: Uuid,
    found: bool,
    provider: String,
    title: Option<String>,
    author: Option<String>,
    thumbnail_url: Option<String>,
}

impl Row {
    fn preview(self) -> Option<Preview> {
        let provider = providers::by_id(&self.provider)?;
        self.found.then(|| Preview {
            id: self.id,
            provider: provider.id.into(),
            provider_name: provider.name.into(),
            kind: provider.kind,
            title: self.title,
            author: self.author,
            has_thumbnail: self.thumbnail_url.is_some(),
        })
    }
}

/// Plain text of at most `MAX_TEXT` characters, or nothing.
fn plain(text: Option<String>) -> Option<String> {
    let text: String = text?
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Where to ask `provider` about `link`.
fn ask_url(st: &AppState, provider: &Provider, link: &Url) -> Result<Url, String> {
    let base = st
        .cfg
        .link_preview_endpoint
        .as_deref()
        .unwrap_or(provider.endpoint);
    let mut url = Url::parse(base).map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("format", "json")
        .append_pair("url", link.as_str());
    Ok(url)
}

/// Whether `image` may be fetched as `provider`'s thumbnail.
fn trusted_image(st: &AppState, provider: &Provider, image: &Url) -> bool {
    match st
        .cfg
        .link_preview_endpoint
        .as_deref()
        .and_then(|e| Url::parse(e).ok())
    {
        Some(stand_in) => image.host() == stand_in.host() && image.port() == stand_in.port(),
        None => providers::trusted_thumbnail(provider, image),
    }
}

/// The body of `response`, or an error once it passes `max` bytes.
async fn read_capped(mut response: reqwest::Response, max: usize) -> Result<Vec<u8>, String> {
    if response.content_length().is_some_and(|n| n > max as u64) {
        return Err("too large".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max {
            return Err("too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// A GET through the guard of outgoing calls.
async fn guarded_get(st: &AppState, url: &Url, max: usize) -> Result<(String, Vec<u8>), String> {
    let stand_in = st.cfg.link_preview_endpoint.is_some();
    let (client, url) = pinned_client(url.as_str(), stand_in, TIMEOUT).await?;
    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("answered {}", response.status()));
    }
    let kind = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    Ok((kind, read_capped(response, max).await?))
}

/// What `provider` says of `link`, or why there is nothing.
async fn ask(st: &AppState, provider: &Provider, link: &Url) -> Result<OEmbed, String> {
    let (kind, body) = guarded_get(st, &ask_url(st, provider, link)?, MAX_ANSWER).await?;
    if kind != "application/json" && kind != "text/json" {
        return Err(format!("not JSON: {kind}"));
    }
    let mut answer: OEmbed = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    answer.title = plain(answer.title);
    answer.author_name = plain(answer.author_name);
    answer.thumbnail_url = answer
        .thumbnail_url
        .and_then(|t| Url::parse(&t).ok())
        .filter(|t| trusted_image(st, provider, t))
        .map(String::from);
    Ok(answer)
}

fn hash(link: &Url) -> Vec<u8> {
    Sha256::digest(link.as_str().as_bytes()).to_vec()
}

/// The preview of `link` in workspace `ws`, asked for by `user`: from the cache, else from its
/// provider. `None` when previews are off, the link is not on the allow-list, or the provider has
/// no preview of it (private files, for one).
pub async fn look_up(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
    link: &str,
) -> ApiResult<Option<Preview>> {
    if !st.cfg.link_previews {
        return Ok(None);
    }
    let Some((link, provider)) = providers::find(link) else {
        return Ok(None);
    };
    let key = hash(&link);
    let kept = sqlx::query_as!(
        Row,
        r#"SELECT id, found, provider, title, author, thumbnail_url FROM link_previews
           WHERE workspace_id = $1 AND url_hash = $2
             AND fetched_at > now() - make_interval(secs => CASE WHEN found THEN $3::float8 ELSE $4::float8 END)"#,
        ws,
        key,
        KEEP_SECS,
        KEEP_MISSING_SECS
    )
    .fetch_optional(&st.pg)
    .await?;
    if let Some(row) = kept {
        return Ok(row.preview());
    }
    throttle::allow_per(st, &format!("previews:user:{user}"), ASKS_PER_PERSON, 3600).await?;
    throttle::allow_per(st, &format!("previews:ws:{ws}"), ASKS_PER_WORKSPACE, 3600).await?;
    let answer = match ask(st, provider, &link).await {
        Ok(a) => Some(a),
        Err(e) => {
            tracing::info!(provider = provider.id, error = %e, "no link preview");
            None
        }
    };
    let found = answer.is_some();
    let answer = answer.unwrap_or(OEmbed {
        title: None,
        author_name: None,
        thumbnail_url: None,
    });
    let row = sqlx::query_as!(
        Row,
        r#"INSERT INTO link_previews
               (workspace_id, url_hash, id, url, found, provider, title, author, thumbnail_url)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
           ON CONFLICT (workspace_id, url_hash) DO UPDATE SET
               found = EXCLUDED.found, provider = EXCLUDED.provider, title = EXCLUDED.title,
               author = EXCLUDED.author, thumbnail_url = EXCLUDED.thumbnail_url, fetched_at = now()
           RETURNING id, found, provider, title, author, thumbnail_url"#,
        ws,
        key,
        Uuid::now_v7(),
        link.as_str(),
        found,
        provider.id,
        answer.title,
        answer.author_name,
        answer.thumbnail_url,
    )
    .fetch_one(&st.pg)
    .await?;
    Ok(row.preview())
}

/// A thumbnail as served, by every route that serves one: its type, never sniffed, never run,
/// kept a day by the browser only.
pub fn image_response(kind: String, body: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'".into()),
            (header::CACHE_CONTROL, "private, max-age=86400".into()),
        ],
        body,
    )
        .into_response()
}

/// The thumbnail of preview `id` of workspace `ws`, as its type and bytes.
pub async fn thumbnail(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
    id: Uuid,
) -> ApiResult<(String, Vec<u8>)> {
    let missing = || ApiError(StatusCode::NOT_FOUND, "no such thumbnail".into());
    if !st.cfg.link_previews {
        return Err(missing());
    }
    let row = sqlx::query!(
        "SELECT provider, thumbnail_url FROM link_previews WHERE workspace_id = $1 AND id = $2",
        ws,
        id
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(missing)?;
    let provider = providers::by_id(&row.provider).ok_or_else(missing)?;
    let image = row
        .thumbnail_url
        .and_then(|t| Url::parse(&t).ok())
        .filter(|t| trusted_image(st, provider, t))
        .ok_or_else(missing)?;
    throttle::allow_per(
        st,
        &format!("thumbnails:user:{user}"),
        THUMBNAILS_PER_PERSON,
        3600,
    )
    .await?;
    let (kind, body) = guarded_get(st, &image, MAX_THUMBNAIL).await.map_err(|e| {
        tracing::info!(provider = provider.id, error = %e, "no thumbnail");
        ApiError(
            StatusCode::BAD_GATEWAY,
            "the provider gave no thumbnail".into(),
        )
    })?;
    if !IMAGE_TYPES.contains(&kind.as_str()) {
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "the provider gave no image".into(),
        ));
    }
    Ok((kind, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_keeps_short_text_without_control_characters() {
        assert_eq!(plain(Some("  A\u{7}b\n ".into())), Some("Ab".into()));
        assert_eq!(plain(Some("   ".into())), None);
        assert_eq!(plain(None), None);
        assert_eq!(
            plain(Some("é".repeat(500))).unwrap().chars().count(),
            MAX_TEXT
        );
    }
}
