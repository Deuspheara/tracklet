//! Reading a Linear workspace through its GraphQL API (a personal API key): teams and their
//! statuses, people, labels, projects, issues (archived ones too) and comments.
//! Cycles, documents, attachments and relations are not read.
//! Owns: `API`, `fetch`. Not allowed: writing.
use super::bundle::*;
use anyhow::{Context as _, bail};
use model::{STATE_BACKLOG, STATE_CANCELED, STATE_DONE, STATE_STARTED, STATE_TODO};
use serde_json::{Value as J, json};

pub const API: &str = "https://api.linear.app/graphql";

const TEAMS: &str = "query($after: String) { page: teams(first: 25, after: $after) {
  pageInfo { hasNextPage endCursor }
  nodes { key name states(first: 50) { nodes { id name type color position } } } } }";
const USERS: &str = "query($after: String) { page: users(first: 100, after: $after) {
  pageInfo { hasNextPage endCursor } nodes { id name email } } }";
const LABELS: &str = "query($after: String) { page: issueLabels(first: 100, after: $after) {
  pageInfo { hasNextPage endCursor } nodes { id name color team { key } } } }";
const PROJECTS: &str = "query($after: String) {
  page: projects(first: 50, after: $after, includeArchived: true) {
  pageInfo { hasNextPage endCursor }
  nodes { id name description state color startDate targetDate lead { id } } } }";
const ISSUES: &str = "query($after: String) {
  page: issues(first: 25, after: $after, includeArchived: true) {
  pageInfo { hasNextPage endCursor }
  nodes { id identifier number title description url priority estimate dueDate createdAt
    archivedAt team { key } state { id } assignee { id } creator { id }
    labels(first: 20) { nodes { id } } project { id } parent { id }
    comments(first: 25) { pageInfo { hasNextPage endCursor }
      nodes { id body createdAt user { id } parent { id } } } } } }";
const COMMENTS: &str = "query($id: String!, $after: String) { issue(id: $id) {
  page: comments(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
    nodes { id body createdAt user { id } parent { id } } } } }";

struct Client<'a> {
    http: reqwest::Client,
    url: &'a str,
    key: &'a str,
}

impl Client<'_> {
    async fn ask(&self, query: &str, variables: J) -> anyhow::Result<J> {
        let response = self
            .http
            .post(self.url)
            .header("authorization", self.key)
            .json(&json!({"query": query, "variables": variables}))
            .send()
            .await
            .context("cannot reach Linear")?;
        let status = response.status();
        let body: J = response
            .json()
            .await
            .with_context(|| format!("Linear answered {status} without JSON"))?;
        if let Some(error) = body["errors"][0]["message"].as_str() {
            bail!("Linear: {error}");
        }
        if !status.is_success() {
            bail!("Linear answered {status}");
        }
        Ok(body["data"].clone())
    }

    /// Every node of a query whose connection is aliased `page`, under `under` in the data.
    async fn all(&self, query: &str, variables: J, under: &[&str]) -> anyhow::Result<Vec<J>> {
        let mut nodes = vec![];
        let mut variables = variables;
        loop {
            let data = self.ask(query, variables.clone()).await?;
            let page = under.iter().fold(&data, |d, key| &d[*key]);
            let found = page["nodes"].as_array().context("Linear sent no list")?;
            nodes.extend(found.iter().cloned());
            if page["pageInfo"]["hasNextPage"] != J::Bool(true) {
                return Ok(nodes);
            }
            variables["after"] = page["pageInfo"]["endCursor"].clone();
        }
    }
}

fn text(v: &J) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn some(v: &J) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn state_kind(kind: &str) -> i64 {
    match kind {
        "unstarted" => STATE_TODO,
        "started" => STATE_STARTED,
        "completed" => STATE_DONE,
        "canceled" => STATE_CANCELED,
        // "backlog" and "triage"
        _ => STATE_BACKLOG,
    }
}

fn comment(c: &J) -> Comment {
    Comment {
        id: text(&c["id"]),
        author: some(&c["user"]["id"]),
        body: text(&c["body"]),
        created: text(&c["createdAt"]),
        parent: some(&c["parent"]["id"]),
    }
}

/// Everything the key can read, from the API at `url`.
pub async fn fetch(url: &str, key: &str) -> anyhow::Result<Bundle> {
    let client = Client {
        http: reqwest::Client::new(),
        url,
        key,
    };
    let start = || json!({"after": null});
    let mut bundle = Bundle {
        source: "linear".into(),
        ..Default::default()
    };
    for t in client.all(TEAMS, start(), &["page"]).await? {
        let mut states: Vec<&J> = t["states"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        // Board order: by kind, then by Linear's position.
        states.sort_by(|a, b| {
            let rank = |s: &J| {
                let kind = state_kind(s["type"].as_str().unwrap_or_default());
                (kind, s["position"].as_f64().unwrap_or(0.))
            };
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        bundle.teams.push(Team {
            key: text(&t["key"]),
            name: text(&t["name"]),
            states: states
                .into_iter()
                .map(|s| State {
                    id: text(&s["id"]),
                    name: text(&s["name"]),
                    kind: state_kind(s["type"].as_str().unwrap_or_default()),
                    color: text(&s["color"]),
                })
                .collect(),
        });
    }
    for u in client.all(USERS, start(), &["page"]).await? {
        bundle.people.push(Person {
            id: text(&u["id"]),
            name: text(&u["name"]),
            email: some(&u["email"]),
        });
    }
    for l in client.all(LABELS, start(), &["page"]).await? {
        bundle.labels.push(Label {
            id: text(&l["id"]),
            name: text(&l["name"]),
            color: text(&l["color"]),
            team: some(&l["team"]["key"]),
        });
    }
    for p in client.all(PROJECTS, start(), &["page"]).await? {
        bundle.projects.push(Project {
            id: text(&p["id"]),
            name: text(&p["name"]),
            summary: text(&p["description"]),
            state: match p["state"].as_str().unwrap_or_default() {
                "planned" => 0,
                "started" | "paused" => 1,
                "completed" => 2,
                "canceled" => 3,
                _ => 4,
            },
            color: text(&p["color"]),
            lead: some(&p["lead"]["id"]),
            start: some(&p["startDate"]),
            target: some(&p["targetDate"]),
        });
    }
    for i in client.all(ISSUES, start(), &["page"]).await? {
        let id = text(&i["id"]);
        let inline = &i["comments"];
        let mut comments: Vec<Comment> = inline["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(comment)
            .collect();
        if inline["pageInfo"]["hasNextPage"] == J::Bool(true) {
            let rest = json!({"id": id, "after": inline["pageInfo"]["endCursor"]});
            let more = client.all(COMMENTS, rest, &["issue", "page"]).await?;
            comments.extend(more.iter().map(comment));
        }
        bundle.issues.push(Issue {
            identifier: text(&i["identifier"]),
            url: text(&i["url"]),
            team: text(&i["team"]["key"]),
            number: i["number"].as_i64().unwrap_or(0),
            title: text(&i["title"]),
            body: text(&i["description"]),
            state: some(&i["state"]["id"]),
            priority: i["priority"].as_f64().unwrap_or(0.) as i64,
            estimate: i["estimate"].as_f64().map(|e| e as i64),
            due: some(&i["dueDate"]),
            assignee: some(&i["assignee"]["id"]),
            creator: some(&i["creator"]["id"]),
            labels: i["labels"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| text(&l["id"]))
                .collect(),
            project: some(&i["project"]["id"]),
            parent: some(&i["parent"]["id"]),
            created: text(&i["createdAt"]),
            archived: some(&i["archivedAt"]),
            comments,
            id,
        });
    }
    Ok(bundle)
}
