//! Reading a GitHub repository's issues through the REST API into one team: labels, milestones
//! (as projects), issues and their comments. Pull requests are left out; GitHub gives no
//! email addresses, so its people come in as members without an account.
//! Owns: `API`, `fetch`. Not allowed: writing.
use super::bundle::*;
use anyhow::{Context as _, bail};
use model::{STATE_CANCELED, STATE_DONE, STATE_TODO};
use serde_json::Value as J;
use std::collections::BTreeMap;

pub const API: &str = "https://api.github.com";
const PAGE: usize = 100;

fn text(v: &J) -> String {
    v.as_str().unwrap_or_default().to_string()
}

struct Client<'a> {
    http: reqwest::Client,
    base: &'a str,
    token: Option<&'a str>,
}

impl Client<'_> {
    /// Every item of a listing.
    async fn all(&self, path: &str, extra: &[(&str, &str)]) -> anyhow::Result<Vec<J>> {
        let mut out = vec![];
        for page in 1.. {
            let per = PAGE.to_string();
            let number = page.to_string();
            let mut request = self
                .http
                .get(format!("{}{path}", self.base))
                .header("accept", "application/vnd.github+json")
                .header("user-agent", "tracklet-import")
                .query(&[("per_page", per.as_str()), ("page", number.as_str())])
                .query(extra);
            if let Some(token) = self.token {
                request = request.bearer_auth(token);
            }
            let response = request.send().await.context("cannot reach GitHub")?;
            let status = response.status();
            let body: J = response
                .json()
                .await
                .with_context(|| format!("GitHub answered {status} without JSON"))?;
            if !status.is_success() {
                bail!("GitHub answered {status}: {}", text(&body["message"]));
            }
            let items = body.as_array().context("GitHub sent no list")?;
            out.extend(items.iter().cloned());
            if items.len() < PAGE {
                break;
            }
        }
        Ok(out)
    }
}

/// The issues of `repository` (`owner/name`) as those of team `key`.
pub async fn fetch(
    base: &str,
    token: Option<&str>,
    repository: &str,
    key: &str,
) -> anyhow::Result<Bundle> {
    if repository.split('/').filter(|p| !p.is_empty()).count() != 2 {
        bail!("name the repository as owner/name");
    }
    let client = Client {
        http: reqwest::Client::new(),
        base,
        token,
    };
    let path = |rest: &str| format!("/repos/{repository}/{rest}");
    let state = |id: &str, name: &str, kind, color: &str| State {
        id: id.into(),
        name: name.into(),
        kind,
        color: color.into(),
    };
    let mut bundle = Bundle {
        source: format!("github:{repository}"),
        teams: vec![Team {
            key: key.to_uppercase(),
            name: repository.rsplit('/').next().unwrap_or(key).into(),
            // The names a new team's own statuses have, so an existing team takes them.
            states: vec![
                state("todo", "Todo", STATE_TODO, "#c7c9d6"),
                state("done", "Done", STATE_DONE, "#30a46c"),
                state("canceled", "Canceled", STATE_CANCELED, "#6e6e80"),
            ],
        }],
        ..Default::default()
    };
    for l in client.all(&path("labels"), &[]).await? {
        bundle.labels.push(Label {
            id: text(&l["name"]),
            name: text(&l["name"]),
            color: text(&l["color"]),
            team: Some(key.to_uppercase()),
        });
    }
    for m in client.all(&path("milestones"), &[("state", "all")]).await? {
        bundle.projects.push(Project {
            id: m["number"].to_string(),
            name: text(&m["title"]),
            summary: text(&m["description"]),
            state: if m["state"] == "closed" { 2 } else { 1 },
            target: m["due_on"].as_str().map(str::to_string),
            ..Default::default()
        });
    }
    let mut comments: BTreeMap<i64, Vec<Comment>> = BTreeMap::new();
    let mut people: BTreeMap<String, String> = BTreeMap::new();
    let mut person = |user: &J| {
        let login = user["login"].as_str()?.to_string();
        let id = user["id"].to_string();
        people.insert(id.clone(), login);
        Some(id)
    };
    for c in client.all(&path("issues/comments"), &[]).await? {
        let url = text(&c["issue_url"]);
        let Some(number) = url.rsplit('/').next().and_then(|n| n.parse().ok()) else {
            continue;
        };
        comments.entry(number).or_default().push(Comment {
            id: c["id"].to_string(),
            author: person(&c["user"]),
            body: text(&c["body"]),
            created: text(&c["created_at"]),
            parent: None,
        });
    }
    let listing = [("state", "all"), ("sort", "created"), ("direction", "asc")];
    for i in client.all(&path("issues"), &listing).await? {
        if i.get("pull_request").is_some() {
            continue;
        }
        let number = i["number"].as_i64().unwrap_or(0);
        let state = match (i["state"].as_str(), i["state_reason"].as_str()) {
            (Some("closed"), Some("not_planned" | "duplicate")) => "canceled",
            (Some("closed"), _) => "done",
            _ => "todo",
        };
        bundle.issues.push(Issue {
            id: number.to_string(),
            identifier: format!("{repository}#{number}"),
            url: text(&i["html_url"]),
            team: key.to_uppercase(),
            number,
            title: text(&i["title"]),
            body: text(&i["body"]),
            state: Some(state.into()),
            assignee: person(&i["assignee"]),
            creator: person(&i["user"]),
            labels: i["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| text(&l["name"]))
                .collect(),
            project: i["milestone"]["number"].as_i64().map(|n| n.to_string()),
            created: text(&i["created_at"]),
            comments: comments.remove(&number).unwrap_or_default(),
            ..Default::default()
        });
    }
    bundle.people = people
        .into_iter()
        .map(|(id, login)| Person {
            id,
            name: login,
            email: None,
        })
        .collect();
    Ok(bundle)
}
