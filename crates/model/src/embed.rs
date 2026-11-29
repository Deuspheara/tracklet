//! What some lines of a rich text stand for: an inline image of an attached file, or a link
//! shown as a card.
//! Owns: `image_url`, `parse_image_url`, `IMAGE_WIDTHS`, `LinkCard`, `link_card`.
use uuid::Uuid;

/// The scheme of the link an image line carries.
pub const IMAGE_SCHEME: &str = "attachment:";

/// The widths an inline image can be set to, in percent of the text column.
pub const IMAGE_WIDTHS: [u8; 4] = [25, 50, 75, 100];

/// The link of an image line showing attachment `id` at `width` percent.
pub fn image_url(id: Uuid, width: u8) -> String {
    match width {
        100.. => format!("{IMAGE_SCHEME}{id}"),
        w => format!("{IMAGE_SCHEME}{id}#{w}"),
    }
}

/// The attachment and width of an image link.
pub fn parse_image_url(url: &str) -> Option<(Uuid, u8)> {
    let rest = url.strip_prefix(IMAGE_SCHEME)?;
    let (id, width) = rest.split_once('#').unwrap_or((rest, "100"));
    let width = width.parse::<u8>().unwrap_or(100).clamp(10, 100);
    Some((Uuid::parse_str(id).ok()?, width))
}

/// How a line that is nothing but a web address is presented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCard {
    pub site: String,
    pub title: String,
}

/// The card of `line` when it is one web address and nothing else. Made from the address
/// alone: nothing is fetched.
pub fn link_card(line: &str) -> Option<LinkCard> {
    let url = line.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    if url.contains(char::is_whitespace) {
        return None;
    }
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let mut parts = rest.split('/').filter(|p| !p.is_empty());
    let host = parts.next()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    if !host.contains('.') {
        return None;
    }
    let path: Vec<&str> = parts.collect();
    let site = match host {
        "github.com" => "GitHub",
        "figma.com" => "Figma",
        "youtube.com" | "youtu.be" => "YouTube",
        "loom.com" => "Loom",
        "docs.google.com" => "Google Docs",
        other => other,
    };
    let title = match (host, path.as_slice()) {
        ("github.com", [owner, repo, "pull", n, ..]) => {
            format!("{owner}/{repo} · Pull request #{n}")
        }
        ("github.com", [owner, repo, "issues", n, ..]) => format!("{owner}/{repo} · Issue #{n}"),
        ("github.com", [owner, repo, "commit", sha, ..]) => {
            let short: String = sha.chars().take(7).collect();
            format!("{owner}/{repo} · Commit {short}")
        }
        ("github.com", [owner, repo]) => format!("{owner}/{repo}"),
        (_, []) => host.to_string(),
        (_, path) => path.join(" / "),
    };
    Some(LinkCard {
        site: site.to_string(),
        title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_links_keep_their_width() {
        let id = Uuid::from_u128(7);
        assert_eq!(parse_image_url(&image_url(id, 100)), Some((id, 100)));
        assert_eq!(parse_image_url(&image_url(id, 25)), Some((id, 25)));
        assert!(parse_image_url("attachment:nope").is_none());
        assert!(parse_image_url("https://x.y").is_none());
    }

    #[test]
    fn only_a_lone_address_is_a_card() {
        let card = link_card(" https://www.github.com/a/b/pull/12/files?x=1 ").expect("a card");
        assert_eq!(
            (card.site.as_str(), card.title.as_str()),
            ("GitHub", "a/b · Pull request #12")
        );
        assert_eq!(link_card("https://x.dev").expect("a card").title, "x.dev");
        assert!(link_card("see https://x.dev").is_none());
        assert!(link_card("https://localhost").is_none());
    }
}
