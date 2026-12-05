//! Which links have a preview, and where to ask for it: the allow-list of oEmbed providers.
//!
//! A link is only compared here: it is never fetched. A provider that knows it is asked at its
//! own fixed endpoint, with the link as a parameter, and only its own image hosts are trusted for
//! a thumbnail.
//! Owns: `Provider`, `PROVIDERS`, `find`, `trusted_thumbnail`. Not allowed: IO.
use url::{Host, Url};

/// What a preview shows: clients pick an icon by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Design,
    Video,
    Board,
}

/// One provider of the allow-list.
#[derive(Debug)]
pub struct Provider {
    /// Stored with each preview, and sent to clients (`figma`, `loom`…).
    pub id: &'static str,
    /// Shown to people.
    pub name: &'static str,
    pub kind: Kind,
    /// Exact host names of its links.
    hosts: &'static [&'static str],
    /// Whether a path of one of those hosts is a link to something it previews.
    path: fn(&Url) -> bool,
    /// Its oEmbed endpoint; the link goes in `url`, and `format=json` is added.
    pub endpoint: &'static str,
    /// The domains its thumbnails may come from (the domain itself or a name under it).
    thumbnails: &'static [&'static str],
}

fn first_segment(url: &Url) -> &str {
    url.path_segments().and_then(|mut s| s.next()).unwrap_or("")
}

fn starts(url: &Url, prefixes: &[&str]) -> bool {
    prefixes.contains(&first_segment(url)) && url.path_segments().is_some_and(|s| s.count() >= 2)
}

/// The allow-list, approved for TRK-183: nothing else is asked.
pub const PROVIDERS: [Provider; 5] = [
    Provider {
        id: "figma",
        name: "Figma",
        kind: Kind::Design,
        hosts: &["figma.com", "www.figma.com"],
        path: |u| starts(u, &["file", "design", "proto", "board", "slides"]),
        endpoint: "https://www.figma.com/api/oembed",
        thumbnails: &["figma.com"],
    },
    Provider {
        id: "loom",
        name: "Loom",
        kind: Kind::Video,
        hosts: &["loom.com", "www.loom.com"],
        path: |u| starts(u, &["share", "embed"]),
        endpoint: "https://www.loom.com/v1/oembed",
        thumbnails: &["loom.com"],
    },
    Provider {
        id: "youtube",
        name: "YouTube",
        kind: Kind::Video,
        hosts: &[
            "youtube.com",
            "www.youtube.com",
            "m.youtube.com",
            "youtu.be",
        ],
        path: |u| {
            if u.host_str() == Some("youtu.be") {
                return !first_segment(u).is_empty();
            }
            (first_segment(u) == "watch" && u.query_pairs().any(|(k, v)| k == "v" && !v.is_empty()))
                || starts(u, &["shorts", "live"])
        },
        endpoint: "https://www.youtube.com/oembed",
        thumbnails: &["ytimg.com"],
    },
    Provider {
        id: "vimeo",
        name: "Vimeo",
        kind: Kind::Video,
        hosts: &["vimeo.com", "www.vimeo.com"],
        path: |u| {
            let first = first_segment(u);
            !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit())
        },
        endpoint: "https://vimeo.com/api/oembed.json",
        thumbnails: &["vimeocdn.com"],
    },
    Provider {
        id: "miro",
        name: "Miro",
        kind: Kind::Board,
        hosts: &["miro.com"],
        path: |u| {
            let mut s = u.path_segments().into_iter().flatten();
            s.next() == Some("app")
                && s.next() == Some("board")
                && s.next().is_some_and(|b| !b.is_empty())
        },
        endpoint: "https://miro.com/api/v1/oembed",
        thumbnails: &["miro.com"],
    },
];

/// The link in the form a provider is asked about, and that provider; `None` for any other link.
/// Only plain web links on the default port, without a user name, qualify; `http` becomes `https`.
pub fn find(link: &str) -> Option<(Url, &'static Provider)> {
    if link.len() > 2_000 {
        return None;
    }
    let mut url = Url::parse(link.trim()).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let Some(Host::Domain(host)) = url.host() else {
        return None;
    };
    let host = host.to_ascii_lowercase();
    let provider = PROVIDERS
        .iter()
        .find(|p| p.hosts.contains(&host.as_str()))?;
    url.set_scheme("https").ok()?;
    url.set_fragment(None);
    (provider.path)(&url).then_some((url, provider))
}

/// The provider of `id`, as stored with a preview.
pub fn by_id(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

/// Whether `image` may be fetched as `provider`'s thumbnail: HTTPS, on the default port, on one
/// of its own image domains.
pub fn trusted_thumbnail(provider: &Provider, image: &Url) -> bool {
    let Some(Host::Domain(host)) = image.host() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    image.scheme() == "https"
        && image.port().is_none()
        && image.username().is_empty()
        && image.password().is_none()
        && provider
            .thumbnails
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(link: &str) -> Option<&'static str> {
        find(link).map(|(_, p)| p.id)
    }

    #[test]
    fn find_knows_the_links_of_each_provider() {
        for (link, want) in [
            (
                "https://www.figma.com/design/abcDEF123/Checkout?node-id=1-2",
                "figma",
            ),
            ("https://figma.com/file/abc/Old", "figma"),
            (
                "https://www.loom.com/share/0281766fa2d04bb788eaf19e65135184",
                "loom",
            ),
            ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", "youtube"),
            ("https://youtu.be/dQw4w9WgXcQ", "youtube"),
            ("https://www.youtube.com/shorts/abc", "youtube"),
            ("https://vimeo.com/76979871", "vimeo"),
            ("https://vimeo.com/76979871/abcdef", "vimeo"),
            ("https://miro.com/app/board/uXjVOOhH2xA=/", "miro"),
            ("http://www.youtube.com/watch?v=x", "youtube"),
            ("HTTPS://WWW.FIGMA.COM/design/a/b", "figma"),
        ] {
            assert_eq!(id(link), Some(want), "{link}");
        }
    }

    #[test]
    fn find_asks_in_https_without_the_fragment() {
        let (url, _) = find("http://vimeo.com/76979871#t=10").unwrap();
        assert_eq!(url.as_str(), "https://vimeo.com/76979871");
    }

    #[test]
    fn find_refuses_look_alikes_and_other_links() {
        for link in [
            "https://figma.com.evil.test/design/a/b",
            "https://evilfigma.com/design/a/b",
            "https://www.figma.com@evil.test/design/a/b",
            "https://user:pass@www.figma.com/design/a/b",
            "https://www.figma.com:8443/design/a/b",
            "https://www.figma.com/",
            "https://www.figma.com/pricing",
            "https://www.figma.com/design",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/@channel",
            "https://vimeo.com/staff",
            "https://miro.com/pricing/",
            "https://miro.com/app/board/",
            "https://docs.google.com/document/d/abc/edit",
            "https://127.0.0.1/design/a/b",
            "https://[::1]/design/a/b",
            "ftp://www.figma.com/design/a/b",
            "javascript:alert(1)",
            "not a link",
        ] {
            assert_eq!(id(link), None, "{link}");
        }
    }

    #[test]
    fn thumbnails_come_only_from_the_providers_own_domains() {
        let yt = by_id("youtube").unwrap();
        let ok = |s: &str| trusted_thumbnail(yt, &Url::parse(s).unwrap());
        assert!(ok("https://i.ytimg.com/vi/x/hqdefault.jpg"));
        assert!(!ok("http://i.ytimg.com/vi/x/hqdefault.jpg"));
        assert!(!ok("https://ytimg.com.evil.test/x.jpg"));
        assert!(!ok("https://evilytimg.com/x.jpg"));
        assert!(!ok("https://i.ytimg.com:8443/x.jpg"));
        assert!(!ok("https://10.0.0.1/x.jpg"));
        assert!(!ok("https://cdn.loom.com/x.jpg"));
    }
}
