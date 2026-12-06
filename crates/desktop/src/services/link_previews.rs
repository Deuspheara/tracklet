//! Link previews (TRK-234): the title, provider and thumbnail of a link to Figma, Loom, YouTube,
//! Vimeo or Miro, asked of the server (`crates/server/src/previews`), once per link and workspace,
//! and kept for the session. The app never fetches the link itself: the server answers for it, and
//! serves its thumbnail. No preview (previews off, a link the provider keeps private) and any
//! failure read the same: the plain link stays, and nothing is reported.
//!
//! Owns: `LinkPreview`, `Shown`, `Tracklet::ensure_link_previews`, `link_previews`.
//! Not allowed: rendering (`screens::shared::link_previews`), deciding which links (`model::link_preview`).
use crate::api_client::ApiClient;
use crate::app::Tracklet;
use gpui::{App, Context, Global, Image};
use reqwest::Method;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// The largest thumbnail taken (the server keeps them under 2 MB).
const MAX_THUMBNAIL: usize = 2 * 1024 * 1024;

/// What the server says of a link.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkPreview {
    /// Names the thumbnail.
    pub id: Uuid,
    /// `figma`, `loom`, `youtube`, `vimeo` or `miro`.
    pub provider: String,
    pub provider_name: String,
    /// `design`, `video` or `board`: the icon shown.
    pub kind: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub has_thumbnail: bool,
}

/// Where a link's card stands.
#[derive(Clone)]
pub enum Shown {
    /// Being asked: nothing is shown yet.
    Asking,
    /// No card: the plain link stays.
    Plain,
    /// The card, with its thumbnail once loaded (`None` while loading or when there is none).
    Card(LinkPreview, Option<Arc<Image>>),
}

/// The previews asked this session, by workspace and link.
#[derive(Default)]
struct Previews(HashMap<(Uuid, String), Shown>);
impl Global for Previews {}

/// `GET` of a link's preview. The link goes in the query, encoded.
pub(crate) fn preview_path(workspace: Uuid, url: &str) -> String {
    format!(
        "/api/link-preview?workspace={workspace}&url={}",
        encode(url)
    )
}

/// `GET` of a preview's thumbnail.
pub(crate) fn thumbnail_path(workspace: Uuid, id: Uuid) -> String {
    format!("/api/link-previews/{id}/thumbnail?workspace={workspace}")
}

/// `s` percent-encoded for a query value: everything but the unreserved characters.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The preview in the server's answer (`{"preview": …}`); `None` when there is none.
pub(crate) fn parse_answer(v: &Value) -> Option<LinkPreview> {
    let p = v.get("preview").filter(|p| !p.is_null())?;
    let text = |k: &str| {
        p[k].as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    Some(LinkPreview {
        id: p["id"].as_str()?.parse().ok()?,
        provider: text("provider")?,
        provider_name: text("provider_name")?,
        kind: text("kind").unwrap_or_else(|| "design".into()),
        title: text("title"),
        author: text("author"),
        has_thumbnail: p["has_thumbnail"].as_bool().unwrap_or(false),
    })
}

/// A thumbnail's bytes as an image, when they are one gpui draws.
pub(crate) fn decode(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let format = crate::services::attach::image_format(&bytes)?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// Where each of `links` stands in `workspace`, in order; a link not asked yet is `Asking`.
pub fn link_previews(cx: &App, workspace: Uuid, links: &[String]) -> Vec<(String, Shown)> {
    let known = cx.try_global::<Previews>();
    links
        .iter()
        .map(|url| {
            let shown = known
                .and_then(|p| p.0.get(&(workspace, url.clone())).cloned())
                .unwrap_or(Shown::Asking);
            (url.clone(), shown)
        })
        .collect()
}

/// Set where a link stands (also how captures show cards without a server).
pub(crate) fn keep(cx: &mut App, key: (Uuid, String), shown: Shown) {
    cx.default_global::<Previews>().0.insert(key, shown);
}

impl Tracklet {
    /// Ask the server about each of `links` not asked yet this session, then about its thumbnail.
    pub(crate) fn ensure_link_previews(&self, links: &[String], cx: &mut Context<Self>) {
        if links.is_empty() {
            return;
        }
        let api = ApiClient::from_sync(&self.sync);
        for url in links {
            let key = (api.workspace, url.clone());
            if cx
                .try_global::<Previews>()
                .is_some_and(|p| p.0.contains_key(&key))
            {
                continue;
            }
            keep(cx, key.clone(), Shown::Asking);
            let api = api.clone();
            cx.spawn(async move |this, cx| {
                let path = preview_path(api.workspace, &key.1);
                let answer = api.call(Method::GET, path, None).await;
                let preview = answer.ok().as_ref().and_then(parse_answer);
                let Some(preview) = preview else {
                    let _ = this.update(cx, |_, cx| {
                        keep(cx, key, Shown::Plain);
                        cx.notify();
                    });
                    return;
                };
                let id = preview.id;
                let wants_thumbnail = preview.has_thumbnail;
                let _ = this.update(cx, |_, cx| {
                    keep(cx, key.clone(), Shown::Card(preview.clone(), None));
                    cx.notify();
                });
                if !wants_thumbnail {
                    return;
                }
                let path = thumbnail_path(api.workspace, id);
                // A thumbnail that does not load leaves the card with its icon.
                let image = api.bytes(path, MAX_THUMBNAIL).await.ok().and_then(decode);
                let mut preview = preview;
                if image.is_none() {
                    preview.has_thumbnail = false;
                }
                let _ = this.update(cx, |_, cx| {
                    keep(cx, key, Shown::Card(preview, image));
                    cx.notify();
                });
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_link_is_sent_encoded_in_the_query() {
        let ws = Uuid::nil();
        assert_eq!(
            preview_path(ws, "https://youtu.be/a b?t=1&x=é"),
            format!(
                "/api/link-preview?workspace={ws}&url=https%3A%2F%2Fyoutu.be%2Fa%20b%3Ft%3D1%26x%3D%C3%A9"
            )
        );
        let id = Uuid::from_u128(7);
        assert_eq!(
            thumbnail_path(ws, id),
            format!("/api/link-previews/{id}/thumbnail?workspace={ws}")
        );
    }

    #[test]
    fn an_answer_reads_as_a_card_or_as_the_plain_link() {
        let id = Uuid::from_u128(1);
        let card = json!({"preview": {
            "id": id.to_string(), "provider": "loom", "provider_name": "Loom", "kind": "video",
            "title": " Checkout walk-through ", "author": "", "has_thumbnail": true
        }});
        assert_eq!(
            parse_answer(&card),
            Some(LinkPreview {
                id,
                provider: "loom".into(),
                provider_name: "Loom".into(),
                kind: "video".into(),
                title: Some("Checkout walk-through".into()),
                author: None,
                has_thumbnail: true,
            })
        );
        // Previews off, or nothing the provider would say.
        assert_eq!(parse_answer(&json!({"preview": null})), None);
        assert_eq!(parse_answer(&json!({})), None);
        assert_eq!(parse_answer(&json!({"preview": {"id": "x"}})), None);
    }

    #[test]
    fn only_images_gpui_draws_are_kept() {
        let png = include_bytes!("../../assets/fixture-attachment.png").to_vec();
        assert!(decode(png).is_some());
        assert!(decode(b"<svg/>".to_vec()).is_none());
    }
}
