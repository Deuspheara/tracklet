//! Deep links (`tracklet://issue/ENG-12`, `tracklet://team-projects/ENG`,
//! `tracklet://page/views`, `tracklet://invite/<code>`, `tracklet://auth/<token>`,
//! `tracklet://signin/<code>`): parsing and formatting.
//!
//! Owns: `DeepLink`, `ListPage`, `parse`, `format_link`, `comment_of`, `format_comment_link`, `parse_uuid`,
//! `is_invite_code`, `is_sign_in_token`, `MAX_LINK_LEN`. Pure functions.
//! Links are untrusted input (any web page can open one): anything not exactly in the expected
//! shape is rejected.
//! Entry points: `parse` (clipboard / OS URL -> target), `format_link` (copy link).
//! Not allowed: gpui, state access (resolving a link to a view lives in `app/actions/links.rs`).
use super::app_grant;
use super::new_issue_link::{self, NewIssueLink};
use uuid::Uuid;

/// The list pages a team and the workspace both have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPage {
    Projects,
    Cycles,
    Views,
}

impl ListPage {
    const ALL: [ListPage; 3] = [ListPage::Projects, ListPage::Cycles, ListPage::Views];

    /// The word used in links.
    fn slug(self) -> &'static str {
        match self {
            ListPage::Projects => "projects",
            ListPage::Cycles => "cycles",
            ListPage::Views => "views",
        }
    }

    fn of(slug: &str) -> Option<ListPage> {
        ListPage::ALL.into_iter().find(|p| p.slug() == slug)
    }
}

/// What a link points to. Ids may be uuids or human names/keys; the app resolves them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeepLink {
    /// Issue identifier such as `ENG-12`.
    Issue(String),
    /// Project uuid or name.
    Project(String),
    /// Initiative uuid or name.
    Initiative(String),
    /// The list of initiatives (`tracklet://page/initiatives`; teams have none).
    Initiatives,
    /// Saved view uuid or name.
    View(String),
    /// Cycle uuid or name.
    Cycle(String),
    /// Team key (`ENG`).
    Team(String),
    /// A list page of one team (`tracklet://team-projects/ENG`).
    TeamPage(ListPage, String),
    /// A list page of the workspace (`tracklet://page/projects`).
    Page(ListPage),
    /// The composer, filled in (`tracklet://new?title=…`).
    NewIssue(Box<NewIssueLink>),
    /// Invitation code (case sensitive): opening it joins the workspace.
    Invite(String),
    /// Emailed sign-in token (case sensitive). Never acted on without a confirmation, and it
    /// never changes which server the app talks to.
    SignIn(String),
    /// The one-time code of a sign-in this app started in the browser (`services::app_grant`).
    SignInGrant(String),
}

const SCHEME: &str = "tracklet://";

/// Longer input is not a link of ours (clipboard dumps, hostile URLs).
pub const MAX_LINK_LEN: usize = 2048;

/// A new issue link carries a description.
const MAX_NEW_LINK_LEN: usize = 24_000;

/// Longest decoded value (names of projects, views, cycles; invitation codes).
const MAX_VALUE_LEN: usize = 256;

/// Percent decoding (`+` is a space); `None` on a broken escape or non UTF-8 bytes.
fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = |at: usize| b.get(at).and_then(|c| (*c as char).to_digit(16));
            out.push((hex(i + 1)? * 16 + hex(i + 2)?) as u8);
            i += 3;
            continue;
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// A team key: 1 to 10 ASCII letters or digits, starting with a letter.
fn is_team_key(s: &str) -> bool {
    (1..=10).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// `ENG-12`.
fn is_identifier(s: &str) -> bool {
    s.split_once('-').is_some_and(|(key, n)| {
        is_team_key(key) && (1..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit())
    })
}

/// A server-issued invitation code: `inv_` + URL-safe base64. The one rule shared by links and
/// the Join form.
pub fn is_invite_code(s: &str) -> bool {
    is_secret(s, "inv_")
}

/// A server-issued sign-in token: `ml_` + URL-safe base64. The one rule shared by links and the
/// code field.
pub fn is_sign_in_token(s: &str) -> bool {
    is_secret(s, "ml_")
}

fn is_secret(s: &str, prefix: &str) -> bool {
    s.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty())
        && s.len() <= MAX_VALUE_LEN
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Parse `tracklet://<kind>/<value>` (surrounding whitespace, a trailing slash, query and
/// fragment are ignored; extra path segments are not).
pub fn parse(s: &str) -> Option<DeepLink> {
    let s = s.trim();
    if s.len() > MAX_NEW_LINK_LEN || s.chars().any(char::is_control) {
        return None;
    }
    let scheme = s.get(..SCHEME.len())?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let after = s[SCHEME.len()..].split('#').next()?;
    let (head, query) = after.split_once('?').unwrap_or((after, ""));
    if head.strip_suffix('/').unwrap_or(head) == "new" {
        let link = new_issue_link::parse_query(query, decode)?;
        return Some(DeepLink::NewIssue(Box::new(link)));
    }
    if s.len() > MAX_LINK_LEN {
        return None;
    }
    let rest = s[SCHEME.len()..].split(['?', '#']).next()?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (kind, raw) = rest.split_once('/')?;
    if raw.contains('/') {
        return None;
    }
    let value = decode(raw)?;
    if value.trim().is_empty() || value.len() > MAX_VALUE_LEN || value.chars().any(char::is_control)
    {
        return None;
    }
    Some(match kind {
        "issue" | "issues" => DeepLink::Issue(is_identifier(&value).then(|| value.to_uppercase())?),
        "project" | "projects" => DeepLink::Project(value),
        "view" | "views" => DeepLink::View(value),
        "cycle" | "cycles" => DeepLink::Cycle(value),
        "team" | "teams" => DeepLink::Team(is_team_key(&value).then(|| value.to_uppercase())?),
        "initiative" | "initiatives" => DeepLink::Initiative(value),
        "page" if value == INITIATIVES_PAGE => DeepLink::Initiatives,
        "page" => DeepLink::Page(ListPage::of(&value)?),
        "team-projects" | "team-cycles" | "team-views" => DeepLink::TeamPage(
            ListPage::of(kind.strip_prefix("team-")?)?,
            is_team_key(&value).then(|| value.to_uppercase())?,
        ),
        "invite" => DeepLink::Invite(is_invite_code(&value).then_some(value)?),
        "auth" => DeepLink::SignIn(is_sign_in_token(&value).then_some(value)?),
        "signin" => DeepLink::SignInGrant(app_grant::is_grant_code(&value).then_some(value)?),
        _ => return None,
    })
}

/// The link text for a target (`tracklet://project/<uuid>`).
pub fn format_link(l: &DeepLink) -> String {
    if let DeepLink::NewIssue(new) = l {
        return new_issue_link::format(new);
    }
    let (k, v) = match l {
        DeepLink::Issue(v) => ("issue".to_string(), v.as_str()),
        DeepLink::Project(v) => ("project".to_string(), v.as_str()),
        DeepLink::Initiative(v) => ("initiative".to_string(), v.as_str()),
        DeepLink::Initiatives => ("page".to_string(), INITIATIVES_PAGE),
        DeepLink::View(v) => ("view".to_string(), v.as_str()),
        DeepLink::Cycle(v) => ("cycle".to_string(), v.as_str()),
        DeepLink::Team(v) => ("team".to_string(), v.as_str()),
        DeepLink::TeamPage(page, v) => (format!("team-{}", page.slug()), v.as_str()),
        DeepLink::Page(page) => ("page".to_string(), page.slug()),
        DeepLink::NewIssue(_) => unreachable!("written above"),
        DeepLink::Invite(v) => ("invite".to_string(), v.as_str()),
        DeepLink::SignIn(v) => ("auth".to_string(), v.as_str()),
        DeepLink::SignInGrant(v) => ("signin".to_string(), v.as_str()),
    };
    format!("{SCHEME}{k}/{v}")
}

/// The `page/…` word of the initiatives list.
const INITIATIVES_PAGE: &str = "initiatives";

/// Fragment prefix of a comment link.
const COMMENT: &str = "comment-";

/// The comment a link points into (`tracklet://issue/ENG-12#comment-<uuid>`).
pub fn comment_of(s: &str) -> Option<Uuid> {
    matches!(parse(s)?, DeepLink::Issue(_)).then_some(())?;
    let fragment = s.trim().split_once('#')?.1;
    parse_uuid(fragment.strip_prefix(COMMENT)?)
}

/// The link to comment `comment` of the issue `identifier`.
pub fn format_comment_link(identifier: &str, comment: Uuid) -> String {
    let issue = format_link(&DeepLink::Issue(identifier.into()));
    format!("{issue}#{COMMENT}{comment}")
}

/// Parse a uuid that may be written with or without hyphens.
pub fn parse_uuid(s: &str) -> Option<Uuid> {
    Uuid::parse_str(s.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_issue_and_project_links() {
        assert_eq!(
            parse(" tracklet://issue/eng-12 \n"),
            Some(DeepLink::Issue("ENG-12".into()))
        );
        let id = "0190a1b2-0000-7000-8000-000000000001";
        assert_eq!(
            parse(&format!("tracklet://project/{id}/?x=1")),
            Some(DeepLink::Project(id.into()))
        );
        assert_eq!(
            parse("tracklet://view/My%20bugs"),
            Some(DeepLink::View("My bugs".into()))
        );
    }

    #[test]
    fn initiative_links_round_trip() {
        for l in [DeepLink::Initiative("Grow".into()), DeepLink::Initiatives] {
            assert_eq!(parse(&format_link(&l)), Some(l));
        }
        assert_eq!(parse("tracklet://team-initiatives/ENG"), None);
    }

    #[test]
    fn rejects_other_schemes_and_empty_values() {
        assert_eq!(parse("https://example.com/issue/ENG-1"), None);
        assert_eq!(parse("tracklet://issue/"), None);
        assert_eq!(parse("tracklet://nope/1"), None);
        assert_eq!(parse("tracklet://issue"), None);
    }

    #[test]
    fn list_pages_round_trip_for_a_team_and_the_workspace() {
        for page in ListPage::ALL {
            for l in [DeepLink::Page(page), DeepLink::TeamPage(page, "ENG".into())] {
                assert_eq!(parse(&format_link(&l)), Some(l));
            }
        }
        assert_eq!(
            parse("tracklet://team-projects/eng"),
            Some(DeepLink::TeamPage(ListPage::Projects, "ENG".into()))
        );
        assert_eq!(parse("tracklet://page/settings"), None);
        assert_eq!(parse("tracklet://team-views/a%20b"), None);
    }

    #[test]
    fn invite_codes_keep_their_case() {
        let l = DeepLink::Invite("inv_AbC-9_z".into());
        assert_eq!(format_link(&l), "tracklet://invite/inv_AbC-9_z");
        assert_eq!(parse(&format_link(&l)), Some(l));
    }

    #[test]
    fn links_and_the_join_form_accept_the_same_codes() {
        use crate::screens::auth::invite_code_from;
        for (code, good) in [("inv_a", true), ("inv_", false), ("abc123", false)] {
            let link = format!("tracklet://invite/{code}");
            let from_link = parse(&link).is_some();
            assert_eq!(from_link, good, "{code}");
            assert_eq!(invite_code_from(&link).is_some(), good, "{code}");
        }
    }

    #[test]
    fn sign_in_links_carry_only_a_token() {
        let l = DeepLink::SignIn("ml_AbC-9_z".into());
        assert_eq!(format_link(&l), "tracklet://auth/ml_AbC-9_z");
        assert_eq!(parse(&format_link(&l)), Some(l.clone()));
        // A server or anything else a link adds is ignored, never followed.
        assert_eq!(
            parse("tracklet://auth/ml_AbC-9_z?server=https://evil.example"),
            Some(l)
        );
        for bad in [
            "tracklet://auth/",
            "tracklet://auth/ml_",
            "tracklet://auth/inv_abc",
            "tracklet://auth/verify/ml_abc",
            "tracklet://auth/ml_a%20b",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn rejects_hostile_and_malformed_input() {
        let long = format!("tracklet://view/{}", "a".repeat(MAX_VALUE_LEN + 1));
        let huge = format!("tracklet://view/a?{}", "q".repeat(MAX_LINK_LEN));
        for bad in [
            "",
            "tracklet:",
            "tracklet://",
            "tracklet:/issue/ENG-1",
            "tracklet://issue/ENG-1/delete",
            "tracklet://issue//ENG-1",
            "tracklet:///issue/ENG-1",
            "tracklet://issue/ENG",
            "tracklet://issue/ENG-",
            "tracklet://issue/-1",
            "tracklet://issue/ENG-1x",
            "tracklet://issue/ENG-1234567890",
            "tracklet://issue/..%2F..%2Fetc",
            "tracklet://team/a%20b",
            "tracklet://invite/a%20b",
            "tracklet://invite/%2e%2e%2f",
            "tracklet://invite/code'; rm -rf /",
            "tracklet://view/%",
            "tracklet://view/%+1",
            "tracklet://view/%ff%fe",
            "tracklet://view/a%00b",
            "tracklet://view/a\u{7}b",
            "tracklet://view/%20",
            "trackl\u{e9}t://issue/ENG-1",
            "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
            long.as_str(),
            huge.as_str(),
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn scheme_is_case_insensitive() {
        assert_eq!(
            parse("Tracklet://team/eng"),
            Some(DeepLink::Team("ENG".into()))
        );
    }

    #[test]
    fn format_then_parse_round_trips() {
        let l = DeepLink::Issue("ENG-3".into());
        assert_eq!(parse(&format_link(&l)), Some(l));
    }

    #[test]
    fn comment_links_name_an_issue_and_a_comment() {
        let id = Uuid::from_u128(42);
        let l = format_comment_link("ENG-3", id);
        assert_eq!(parse(&l), Some(DeepLink::Issue("ENG-3".into())));
        assert_eq!(comment_of(&l), Some(id));
        for plain in [
            "tracklet://issue/ENG-3",
            "tracklet://issue/ENG-3#comment-nope",
            &format!("tracklet://team/ENG#comment-{id}"),
        ] {
            assert_eq!(comment_of(plain), None, "{plain}");
        }
    }
}
