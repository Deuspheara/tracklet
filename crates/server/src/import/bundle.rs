//! What a source is read into: plain data in the source's own ids, saveable as JSON.
//! Owns: `Bundle` and its parts, `parse_day`, `parse_instant`.
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bundle {
    /// Names the source; ids are unique within it ("linear", "github:owner/repo").
    pub source: String,
    pub people: Vec<Person>,
    pub teams: Vec<Team>,
    pub labels: Vec<Label>,
    pub projects: Vec<Project>,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    /// The identifier prefix; an existing team with this key takes the issues.
    pub key: String,
    pub name: String,
    /// In board order.
    pub states: Vec<State>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub id: String,
    pub name: String,
    /// `model::STATE_*`.
    pub kind: i64,
    pub color: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Label {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Key of the team it belongs to; none for a workspace label.
    pub team: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// `Project.state`.
    pub state: i64,
    pub color: String,
    pub lead: Option<String>,
    /// `YYYY-MM-DD`.
    pub start: Option<String>,
    pub target: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Issue {
    pub id: String,
    /// What the source calls it ("LIN-12", "#12"), and where it is there.
    pub identifier: String,
    pub url: String,
    pub team: String,
    /// Order within its team.
    pub number: i64,
    pub title: String,
    /// Markdown.
    pub body: String,
    pub state: Option<String>,
    /// 0 none, 1 urgent to 4 low.
    pub priority: i64,
    pub estimate: Option<i64>,
    pub due: Option<String>,
    pub assignee: Option<String>,
    pub creator: Option<String>,
    pub labels: Vec<String>,
    pub project: Option<String>,
    pub parent: Option<String>,
    /// RFC 3339.
    pub created: String,
    pub archived: Option<String>,
    pub comments: Vec<Comment>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub id: String,
    pub author: Option<String>,
    pub body: String,
    pub created: String,
    pub parent: Option<String>,
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date.
pub fn parse_day(date: &str) -> Option<i64> {
    let mut parts = date.get(..10)?.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Milliseconds since 1970 of an RFC 3339 instant (`2026-03-01T10:00:00.5+01:00`).
pub fn parse_instant(text: &str) -> Option<i64> {
    let day = parse_day(text)?;
    let time = text.get(11..)?;
    let num = |at: usize| time.get(at..at + 2)?.parse::<i64>().ok();
    let (h, min, s) = (num(0)?, num(3)?, num(6)?);
    let mut rest = time.get(8..)?;
    let mut ms = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits: String = fraction.chars().take_while(char::is_ascii_digit).collect();
        rest = &fraction[digits.len()..];
        ms = format!("{digits:0<3}")[..3].parse().ok()?;
    }
    let offset = match rest.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let h: i64 = rest.get(1..3)?.parse().ok()?;
            let m: i64 = rest.get(4..6)?.parse().ok()?;
            let all = h * 60 + m;
            if sign == '+' { all } else { -all }
        }
        _ => 0,
    };
    Some(((day * 24 + h) * 60 + min - offset) * 60_000 + s * 1_000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_instants_are_read() {
        assert_eq!(parse_day("1970-01-02"), Some(1));
        assert_eq!(parse_instant("1970-01-01T00:00:01Z"), Some(1_000));
        assert_eq!(parse_instant("1970-01-01T01:00:00.25+01:00"), Some(250));
        assert_eq!(
            parse_instant("2024-02-29T12:00:00Z"),
            Some(1_709_208_000_000)
        );
        assert_eq!(parse_instant("yesterday"), None);
    }
}
