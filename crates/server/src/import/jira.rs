//! Reading one Jira project into a `Bundle` (ADR 0031): through Jira's REST API (Jira Cloud with an
//! account's email and API token, Data Center with a personal access token), or from the CSV file
//! Jira's issue search exports. Statuses come by category, people as members without accounts
//! unless Jira gives an email that matches a member.
//!
//! The site's address is typed by a person: it is called only through the private-address check
//! with pinned addresses and no redirect (`outgoing::send::pinned_client`); every address is built
//! from the checked base, links in answers are never followed, and errors carry statuses only.
//! Owns: `Source`, `Credentials`, `fetch`, `from_csv`, `Limits`.
//! Not allowed: keeping or logging the token, or putting an answer's body into an error.
use super::bundle::*;
use anyhow::{Context as _, bail};
use base64::Engine as _;
use model::{STATE_CANCELED, STATE_DONE, STATE_STARTED, STATE_TODO};
use serde_json::Value as J;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How much one run takes at most.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub issues: usize,
    pub comments: usize,
    pub description: usize,
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            issues: 10_000,
            comments: 100,
            description: 100_000,
            time: Duration::from_secs(30 * 60),
        }
    }
}

/// How to sign in to the site. Never kept: used for one run.
pub enum Credentials {
    /// Jira Cloud: an Atlassian account's email and API token.
    Cloud {
        email: String,
        token: connectors::Secret,
    },
    /// Data Center: a personal access token.
    Bearer(connectors::Secret),
}

const PAGE: usize = 100;
const FIELDS: &str = "summary,description,status,priority,labels,assignee,reporter,creator,\
                      created,duedate,parent,comment";

fn text(v: &J) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn cut(s: &str, chars: usize) -> String {
    s.chars().take(chars).collect()
}

/// A project key as Jira writes it: what goes into a query.
pub fn project_key(key: &str) -> anyhow::Result<String> {
    let k = key.trim().to_ascii_uppercase();
    let ok = !k.is_empty()
        && k.len() <= 20
        && k.starts_with(|c: char| c.is_ascii_uppercase())
        && k.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    if !ok {
        bail!("not a Jira project key");
    }
    Ok(k)
}

/// The number of `KEY-12`.
fn number_of(key: &str) -> i64 {
    key.rsplit('-')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// `new`, `indeterminate` or `done` (or the words a CSV export uses) as a status kind.
fn kind_of(category: &str, name: &str) -> i64 {
    let c = category.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    if c == "done" {
        if ["cancel", "won't", "wont", "reject", "duplicate", "declined"]
            .iter()
            .any(|w| n.contains(w))
        {
            return STATE_CANCELED;
        }
        return STATE_DONE;
    }
    if c == "indeterminate" || c == "in progress" {
        return STATE_STARTED;
    }
    if c.is_empty() {
        if ["done", "closed", "resolved"].iter().any(|w| n.contains(w)) {
            return STATE_DONE;
        }
        if ["progress", "review", "doing", "testing"]
            .iter()
            .any(|w| n.contains(w))
        {
            return STATE_STARTED;
        }
    }
    STATE_TODO
}

fn color_of(kind: i64) -> &'static str {
    match kind {
        STATE_STARTED => "#f2c94c",
        STATE_DONE => "#30a46c",
        STATE_CANCELED => "#6e6e80",
        _ => "#c7c9d6",
    }
}

/// Jira's priorities as 1 (urgent) to 4 (low); 0 when unknown.
fn priority_of(name: &str) -> i64 {
    match name.to_ascii_lowercase().as_str() {
        "highest" | "blocker" | "critical" => 1,
        "high" | "major" => 2,
        "medium" => 3,
        "low" | "lowest" | "minor" | "trivial" => 4,
        _ => 0,
    }
}

/// An instant as Jira's API writes it (`…T10:00:00.000+0100`), in RFC 3339.
fn api_time(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() > 5 && matches!(b[b.len() - 5], b'+' | b'-') && b[b.len() - 3] != b':' {
        let (head, tail) = s.split_at(s.len() - 2);
        return format!("{head}:{tail}");
    }
    s.to_string()
}

/// An instant as a CSV export writes it (`02/Dec/26 10:05 AM`, or ISO), in RFC 3339 (UTC).
fn csv_time(s: &str) -> Option<String> {
    let s = s.trim();
    if parse_instant(s).is_some() {
        return Some(s.to_string());
    }
    if s.len() >= 16 && s.as_bytes()[4] == b'-' && s.as_bytes()[10] == b' ' {
        return Some(format!("{}T{}:00Z", &s[..10], &s[11..16]));
    }
    let (date, rest) = s.split_once(' ')?;
    let mut parts = date.split('/');
    let (d, mon, y) = (parts.next()?, parts.next()?, parts.next()?);
    let months = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let m = months.iter().position(|x| mon.eq_ignore_ascii_case(x))? + 1;
    let d: u32 = d.parse().ok()?;
    let y: u32 = y.parse().ok()?;
    let y = if y < 100 { 2000 + y } else { y };
    let (clock, half) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
    let (h, min) = clock.split_once(':')?;
    let (mut h, min): (u32, u32) = (h.parse().ok()?, min.parse().ok()?);
    match half.to_ascii_uppercase().as_str() {
        "PM" if h < 12 => h += 12,
        "AM" if h == 12 => h = 0,
        _ => {}
    }
    if h > 23 || min > 59 || !(1..=31).contains(&d) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:00Z"))
}

/// What a run reads: the site's API or an export.
pub enum Source {
    Api {
        /// The site, checked: `https://acme.atlassian.net`.
        base: String,
        credentials: Credentials,
        project: String,
    },
    Csv {
        text: String,
        project: String,
    },
}

/// People met while reading, by their Jira id.
#[derive(Default)]
struct People(BTreeMap<String, Person>);

impl People {
    /// The id of `user` (an API user object), remembered with its name and email.
    fn api(&mut self, user: &J) -> Option<String> {
        let id = user["accountId"]
            .as_str()
            .or(user["key"].as_str())
            .or(user["name"].as_str())?;
        let id = cut(id, 128);
        self.0.entry(id.clone()).or_insert_with(|| Person {
            id: id.clone(),
            name: cut(&text(&user["displayName"]), 200),
            email: user["emailAddress"]
                .as_str()
                .filter(|e| e.contains('@'))
                .map(str::to_string),
        });
        Some(id)
    }

    /// The id of someone a CSV names by name only.
    fn named(&mut self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let id = format!("name:{}", cut(name, 200));
        self.0.entry(id.clone()).or_insert_with(|| Person {
            id: id.clone(),
            name: cut(name, 200),
            email: None,
        });
        Some(id)
    }
}

/// States met while reading, in first-seen order within their kind.
#[derive(Default)]
struct States(Vec<State>);

impl States {
    fn add(&mut self, name: &str, category: &str) -> Option<String> {
        let name = cut(name.trim(), 100);
        if name.is_empty() {
            return None;
        }
        if !self.0.iter().any(|s| s.id == name) {
            let kind = kind_of(category, &name);
            self.0.push(State {
                id: name.clone(),
                name: name.clone(),
                kind,
                color: color_of(kind).into(),
            });
        }
        Some(name)
    }

    /// In board order: to do, started, done, canceled.
    fn ordered(mut self) -> Vec<State> {
        if self.0.is_empty() {
            self.add("To Do", "new");
        }
        self.0.sort_by_key(|s| s.kind);
        self.0
    }
}

struct Client {
    http: reqwest::Client,
    base: String,
    credentials: Credentials,
    started: Instant,
    limits: Limits,
    /// Bytes read so far in this run.
    read: std::sync::atomic::AtomicUsize,
}

/// The largest answer read, and the most read in one run.
const MAX_ANSWER: usize = 16 << 20;
const MAX_RUN_BYTES: usize = 256 << 20;

impl Client {
    async fn get(&self, path: &str, query: &[(&str, String)]) -> anyhow::Result<Option<J>> {
        if self.started.elapsed() > self.limits.time {
            bail!("the import took too long");
        }
        let mut request = self
            .http
            .get(format!("{}{path}", self.base))
            .header("accept", "application/json")
            .header("user-agent", "Tracklet-Import")
            .query(query);
        request = match &self.credentials {
            Credentials::Cloud { email, token } => {
                let pair = format!("{email}:{}", token.expose());
                let encoded = base64::engine::general_purpose::STANDARD.encode(pair);
                request.header("authorization", format!("Basic {encoded}"))
            }
            Credentials::Bearer(token) => request.bearer_auth(token.expose()),
        };
        let response = request
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("Jira could not be reached: {}", e.without_url()))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            bail!("Jira refused the sign-in ({status}): check the email and token");
        }
        if !status.is_success() {
            bail!("Jira answered {status}");
        }
        // Read as it comes, and stopped at the limits: the site is anybody's.
        let mut response = response;
        let mut body = vec![];
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| anyhow::anyhow!("Jira's answer broke off: {}", e.without_url()))?
        {
            body.extend_from_slice(&chunk);
            let total = self
                .read
                .fetch_add(chunk.len(), std::sync::atomic::Ordering::Relaxed);
            if body.len() > MAX_ANSWER {
                bail!("Jira's answer is too large");
            }
            if total + chunk.len() > MAX_RUN_BYTES {
                bail!("Jira sent more than an import reads");
            }
        }
        Ok(Some(
            serde_json::from_slice(&body).context("Jira did not answer in JSON")?,
        ))
    }

    /// Every issue of the project, oldest first: Cloud's `search/jql` with page tokens, else
    /// Data Center's `search` with offsets.
    /// Each issue handed to `each` as soon as its page is read; answers how many.
    async fn issues(&self, project: &str, mut each: impl FnMut(&J)) -> anyhow::Result<usize> {
        let jql = format!("project = \"{project}\" ORDER BY created ASC");
        let mut count = 0;
        let mut token: Option<String> = None;
        let mut seen = std::collections::HashSet::new();
        let mut cloud = true;
        loop {
            let mut query = vec![
                ("jql", jql.clone()),
                ("fields", FIELDS.to_string()),
                ("maxResults", PAGE.to_string()),
            ];
            let found = if cloud {
                if let Some(t) = &token {
                    query.push(("nextPageToken", t.clone()));
                }
                match self.get("/rest/api/2/search/jql", &query).await? {
                    Some(found) => found,
                    None if count == 0 => {
                        cloud = false;
                        continue;
                    }
                    None => bail!("Jira stopped answering the search"),
                }
            } else {
                query.push(("startAt", count.to_string()));
                self.get("/rest/api/2/search", &query)
                    .await?
                    .context("this is not a Jira site")?
            };
            let page = found["issues"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let empty = page.is_empty();
            count += page.len();
            page.iter().for_each(&mut each);
            if count > self.limits.issues {
                bail!("the project has more than {} issues", self.limits.issues);
            }
            if empty {
                break;
            }
            if cloud {
                let next = found["nextPageToken"].as_str().map(|t| cut(t, 2000));
                let again = next.as_ref().is_some_and(|t| !seen.insert(t.clone()));
                if found["isLast"].as_bool() == Some(true) || next.is_none() || again {
                    break;
                }
                token = next;
            } else {
                let total = found["total"].as_u64().unwrap_or(0) as usize;
                if count >= total {
                    break;
                }
            }
        }
        Ok(count)
    }
}

/// A new bundle for one team.
fn bundle(source: String, key: &str, name: &str) -> Bundle {
    Bundle {
        source,
        teams: vec![Team {
            key: key.to_string(),
            name: cut(name, 100),
            states: vec![],
        }],
        ..Default::default()
    }
}

/// Read `project` from the site at `base` (already checked) through `http` (pinned).
pub async fn fetch(
    http: reqwest::Client,
    base: &str,
    credentials: Credentials,
    project: &str,
    limits: Limits,
) -> anyhow::Result<Bundle> {
    let project = project_key(project)?;
    let base = base.trim_end_matches('/').to_string();
    let client = Client {
        http,
        base: base.clone(),
        credentials,
        started: Instant::now(),
        limits,
        read: Default::default(),
    };
    let about = client
        .get(&format!("/rest/api/2/project/{project}"), &[])
        .await?
        .context("no such project on this Jira site")?;
    let host = url::Url::parse(&base)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let mut out = bundle(
        format!("jira:{host}:{project}"),
        &project,
        about["name"].as_str().unwrap_or(&project),
    );
    let mut people = People::default();
    let mut states = States::default();
    let mut labels: BTreeMap<String, ()> = BTreeMap::new();
    let prefix = format!("{project}-");
    client
        .issues(&project, |i| {
            let f = &i["fields"];
            let key = text(&i["key"]);
            // `KEY-12` of this project only: it becomes the issue's name and address.
            let numbered = key.strip_prefix(&prefix).is_some_and(|n| {
                !n.is_empty() && n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit())
            });
            let id = i["id"]
                .as_str()
                .filter(|id| id.len() <= 40)
                .map(str::to_string);
            let (true, Some(id)) = (numbered, id) else {
                return;
            };
            let state = states.add(
                &text(&f["status"]["name"]),
                &text(&f["status"]["statusCategory"]["key"]),
            );
            let mut comments = vec![];
            for c in f["comment"]["comments"]
                .as_array()
                .into_iter()
                .flatten()
                .take(limits.comments)
            {
                comments.push(Comment {
                    id: text(&c["id"]),
                    author: people.api(&c["author"]),
                    body: cut(&text(&c["body"]), limits.description),
                    created: api_time(&text(&c["created"])),
                    parent: None,
                });
            }
            let issue_labels: Vec<String> = f["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str())
                .map(|l| cut(l, 100))
                .collect();
            for l in &issue_labels {
                labels.insert(l.clone(), ());
            }
            out.issues.push(Issue {
                id,
                url: format!("{base}/browse/{key}"),
                number: number_of(&key),
                identifier: key,
                team: project.clone(),
                title: cut(&text(&f["summary"]), 1000),
                body: cut(&text(&f["description"]), limits.description),
                state,
                priority: priority_of(&text(&f["priority"]["name"])),
                due: f["duedate"].as_str().map(str::to_string),
                assignee: people.api(&f["assignee"]),
                creator: people
                    .api(&f["reporter"])
                    .or_else(|| people.api(&f["creator"])),
                labels: issue_labels,
                parent: f["parent"]["id"].as_str().map(str::to_string),
                created: api_time(&text(&f["created"])),
                comments,
                ..Default::default()
            });
        })
        .await?;
    finish(&mut out, people, states, labels, &project);
    Ok(out)
}

fn finish(
    out: &mut Bundle,
    people: People,
    states: States,
    labels: BTreeMap<String, ()>,
    project: &str,
) {
    out.teams[0].states = states.ordered();
    out.people = people.0.into_values().collect();
    out.labels = labels
        .into_keys()
        .map(|name| Label {
            id: name.clone(),
            name,
            color: "#8b8fa3".into(),
            team: Some(project.to_string()),
        })
        .collect();
}

/// Read Jira's CSV export ("Export: CSV (all fields)") of one project.
pub fn from_csv(csv_text: &str, project: &str, limits: Limits) -> anyhow::Result<Bundle> {
    let project = project_key(project)?;
    let table = model::csv::parse(csv_text).map_err(|e| anyhow::anyhow!("{e}"))?;
    let at = |name: &str| -> Vec<usize> {
        table
            .headers
            .iter()
            .enumerate()
            .filter(|(_, h)| h.trim().eq_ignore_ascii_case(name))
            .map(|(i, _)| i)
            .collect()
    };
    let one = |name: &str| at(name).first().copied();
    let (Some(summary), Some(key_col)) = (one("Summary"), one("Issue key")) else {
        bail!("this is not a Jira export: it needs the Summary and Issue key columns");
    };
    let id_col = one("Issue id");
    let cell = |row: &Vec<String>, col: Option<usize>| -> String {
        col.and_then(|c| row.get(c))
            .map(|v| model::csv::unguard(v).trim().to_string())
            .unwrap_or_default()
    };
    let mut out = bundle(format!("jira:csv:{project}"), &project, &project);
    let mut people = People::default();
    let mut states = States::default();
    let mut labels: BTreeMap<String, ()> = BTreeMap::new();
    if table.rows.len() > limits.issues {
        bail!("the file has more than {} issues", limits.issues);
    }
    // Ids of parents are Jira's issue ids; a parent may be named by key.
    let ids_by_key: BTreeMap<String, String> = table
        .rows
        .iter()
        .map(|r| {
            let key = cell(r, Some(key_col));
            let id = id_col.map(|c| cell(r, Some(c))).filter(|i| !i.is_empty());
            (key.clone(), id.unwrap_or(key))
        })
        .collect();
    for row in &table.rows {
        let key = cell(row, Some(key_col));
        if !key.to_ascii_uppercase().starts_with(&format!("{project}-")) {
            continue;
        }
        let id = ids_by_key.get(&key).cloned().unwrap_or_else(|| key.clone());
        let state = states.add(
            &cell(row, one("Status")),
            &cell(row, one("Status Category")),
        );
        let mut issue_labels = vec![];
        for c in at("Labels") {
            let l = cell(row, Some(c));
            if !l.is_empty() {
                labels.insert(cut(&l, 100), ());
                issue_labels.push(cut(&l, 100));
            }
        }
        let mut comments = vec![];
        for (n, c) in at("Comment").into_iter().take(limits.comments).enumerate() {
            let raw = cell(row, Some(c));
            if raw.is_empty() {
                continue;
            }
            // `date;author;body`: the body may hold more `;`.
            let mut parts = raw.splitn(3, ';');
            let (when, who, body) = (parts.next(), parts.next(), parts.next());
            let (created, author, body) = match (when.and_then(csv_time), who, body) {
                (Some(t), Some(w), Some(b)) => (t, people.named(w), b.to_string()),
                _ => (String::new(), None, raw.clone()),
            };
            comments.push(Comment {
                id: format!("{id}/{n}"),
                author,
                body: cut(&body, limits.description),
                created,
                parent: None,
            });
        }
        let created = csv_time(&cell(row, one("Created"))).unwrap_or_default();
        let parent_key = cell(row, one("Parent"));
        let parent_id = cell(row, one("Parent id"));
        let parent = if !parent_id.is_empty() {
            Some(parent_id)
        } else {
            ids_by_key.get(&parent_key).cloned()
        };
        let due = csv_time(&cell(row, one("Due date"))).map(|t| t[..10].to_string());
        out.issues.push(Issue {
            id,
            url: String::new(),
            number: number_of(&key),
            identifier: key,
            team: project.clone(),
            title: cut(&cell(row, Some(summary)), 1000),
            body: cut(&cell(row, one("Description")), limits.description),
            state,
            priority: priority_of(&cell(row, one("Priority"))),
            due,
            assignee: people.named(&cell(row, one("Assignee"))),
            creator: people.named(&cell(row, one("Reporter"))),
            labels: issue_labels,
            parent,
            created,
            comments,
            ..Default::default()
        });
    }
    finish(&mut out, people, states, labels, &project);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_statuses_and_keys_are_read() {
        assert_eq!(
            api_time("2026-01-02T10:00:00.000+0100"),
            "2026-01-02T10:00:00.000+01:00"
        );
        assert!(parse_instant(&api_time("2026-01-02T10:00:00.000+0100")).is_some());
        assert_eq!(
            csv_time("02/Dec/26 1:05 PM").as_deref(),
            Some("2026-12-02T13:05:00Z")
        );
        assert_eq!(
            csv_time("02/Dec/26 12:05 AM").as_deref(),
            Some("2026-12-02T00:05:00Z")
        );
        assert_eq!(csv_time("yesterday"), None);
        assert_eq!(kind_of("indeterminate", "In Review"), STATE_STARTED);
        assert_eq!(kind_of("done", "Won't Do"), STATE_CANCELED);
        assert_eq!(kind_of("", "Closed"), STATE_DONE);
        assert_eq!(priority_of("Highest"), 1);
        assert_eq!(number_of("ENG-42"), 42);
        assert!(project_key("eng").is_ok());
        for bad in ["", "E\"NG", "1AB", "a b"] {
            assert!(project_key(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_export_becomes_one_team() {
        let csv = "Summary,Issue key,Issue id,Status,Status Category,Priority,Assignee,Reporter,\
                   Created,Labels,Labels,Comment,Parent id,Description\n\
                   First,ENG-1,10001,To Do,To Do,High,Ada,Bob,02/Dec/26 10:00 AM,ui,,\
                   \"02/Dec/26 11:00 AM;Bob;Looks good; ship it\",,Text\n\
                   Second,ENG-2,10002,Done,Done,Low,,Ada,03/Dec/26 9:00 AM,ui,api,,10001,\n\
                   Other,OPS-1,20001,To Do,To Do,,,,03/Dec/26 9:00 AM,,,,,\n";
        let b = from_csv(csv, "eng", Limits::default()).unwrap();
        assert_eq!(b.issues.len(), 2);
        assert_eq!(b.teams[0].key, "ENG");
        assert_eq!(b.teams[0].states.len(), 2);
        let first = &b.issues[0];
        assert_eq!((first.number, first.priority), (1, 2));
        assert_eq!(first.comments[0].body, "Looks good; ship it");
        assert_eq!(b.issues[1].parent.as_deref(), Some("10001"));
        assert_eq!(b.labels.len(), 2);
        assert_eq!(b.people.len(), 2);
        assert!(from_csv("a,b\n1,2\n", "ENG", Limits::default()).is_err());
    }
}
