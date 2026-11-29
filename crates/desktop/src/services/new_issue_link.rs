//! Links that open the composer filled in:
//! `tracklet://new?team=ENG&title=...&description=...&status=...&priority=...&assignee=...&labels=a,b&project=...`
//!
//! Owns: `NewIssueLink`, `parse_query`, `format`. Pure functions. Values are names as people
//! write them (a team key, a status name, "me" or a person's name or address); the app resolves
//! them and leaves out what it cannot. Untrusted input: sizes are limited, unknown keys and
//! control characters refuse the link, and opening one creates nothing.

/// Longest title and description a link may carry (characters).
const TITLE: usize = 500;
const DESCRIPTION: usize = 6_000;
/// Longest other value.
const VALUE: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewIssueLink {
    pub team: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    pub project: Option<String>,
}

/// The query of a `new` link; `decode` undoes percent escapes.
pub fn parse_query(query: &str, decode: impl Fn(&str) -> Option<String>) -> Option<NewIssueLink> {
    let mut link = NewIssueLink::default();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, raw) = pair.split_once('=')?;
        let value = decode(raw)?;
        let long = key == "description";
        let allowed = |c: char| !c.is_control() || (long && matches!(c, '\n' | '\t' | '\r'));
        let limit = match key {
            "title" => TITLE,
            "description" => DESCRIPTION,
            _ => VALUE,
        };
        if value.chars().count() > limit || !value.chars().all(allowed) {
            return None;
        }
        let value = Some(value.replace('\r', "")).filter(|v| !v.trim().is_empty());
        match key {
            "team" => link.team = value,
            "title" => link.title = value,
            "description" => link.description = value,
            "status" => link.status = value,
            "priority" => link.priority = value,
            "assignee" => link.assignee = value,
            "labels" => {
                link.labels = value
                    .iter()
                    .flat_map(|v| v.split(','))
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            }
            "project" => link.project = value,
            _ => return None,
        }
    }
    Some(link)
}

/// Percent encoding of everything but unreserved characters.
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The link text for `link`.
pub fn format(link: &NewIssueLink) -> String {
    let labels = (!link.labels.is_empty()).then(|| {
        // The comma separates labels, so it is written literally between encoded names.
        link.labels
            .iter()
            .map(|l| encode(l))
            .collect::<Vec<_>>()
            .join(",")
    });
    let fields = [
        ("team", &link.team),
        ("title", &link.title),
        ("description", &link.description),
        ("status", &link.status),
        ("priority", &link.priority),
        ("assignee", &link.assignee),
        ("project", &link.project),
    ];
    let mut query: Vec<String> = fields
        .into_iter()
        .filter_map(|(k, v)| Some(format!("{k}={}", encode(v.as_deref()?))))
        .collect();
    query.extend(labels.map(|l| format!("labels={l}")));
    match query.len() {
        0 => "tracklet://new".into(),
        _ => format!("tracklet://new?{}", query.join("&")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::deep_link::{DeepLink, parse};

    #[test]
    fn a_link_written_is_read_back() {
        let link = NewIssueLink {
            team: Some("ENG".into()),
            title: Some("Crash on start & more".into()),
            description: Some("Line one\nLine é two".into()),
            priority: Some("high".into()),
            labels: vec!["Bug".into(), "UI polish".into()],
            ..Default::default()
        };
        let text = format(&link);
        assert_eq!(parse(&text), Some(DeepLink::NewIssue(Box::new(link))));
        assert_eq!(
            parse("tracklet://new/"),
            Some(DeepLink::NewIssue(Box::default()))
        );
    }

    #[test]
    fn hostile_links_are_refused() {
        for bad in [
            "tracklet://new?team=ENG&token=x",
            "tracklet://new?title=a%00b",
            "tracklet://new?title=a%0Ab",
            "tracklet://new?title",
            "tracklet://new/extra?title=a",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        let long = format!("tracklet://new?title={}", "a".repeat(600));
        assert_eq!(parse(&long), None);
    }
}
