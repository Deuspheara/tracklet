//! The web API under a seeded workspace: latency, bytes and database statements per read, reads
//! made side by side, and the first read after a change made elsewhere.
//!
//! Needs a server with the development sign-in and one process (the statement counts come from its
//! `/metrics`). Latency depends on the machine, so only statement counts are checked against
//! budgets (`perf/web-budgets.json`); the rest is reported.
//! Owns: `Options`, `run`.
use crate::percentile;
use anyhow::{Context as _, ensure};
use serde_json::{Value as J, json};
use std::time::Instant;
use uuid::Uuid;

pub struct Options {
    pub base: String,
    pub email: String,
    /// Reads of each route, one after another.
    pub samples: usize,
    /// Readers side by side, each making `samples` reads of the issue list.
    pub side_by_side: Vec<usize>,
    /// A budget file; the run fails when a route runs more statements than it allows.
    pub budgets: Option<String>,
}

#[derive(Clone)]
struct Web {
    http: reqwest::Client,
    base: String,
    cookie: String,
}

struct Read {
    millis: f64,
    bytes: usize,
}

impl Web {
    async fn sign_in(base: &str, email: &str) -> anyhow::Result<Web> {
        let http = reqwest::Client::new();
        let answer = http
            .post(format!("{base}/api/web/auth/dev"))
            .header("x-tracklet-web", "1")
            .json(&json!({ "email": email }))
            .send()
            .await?;
        ensure!(
            answer.status().is_success(),
            "sign-in refused: is DEV_AUTH on? {}",
            answer.status()
        );
        let cookie = answer
            .headers()
            .get("set-cookie")
            .context("no session cookie")?
            .to_str()?
            .split(';')
            .next()
            .unwrap_or_default()
            .to_string();
        Ok(Web {
            http,
            base: base.to_string(),
            cookie,
        })
    }

    /// One read, timed to the last byte, as a browser that takes gzip asks for it.
    async fn read(&self, path: &str) -> anyhow::Result<Read> {
        let started = Instant::now();
        let answer = self
            .http
            .get(format!("{}/api/web{path}", self.base))
            .header("cookie", &self.cookie)
            .header("accept-encoding", "gzip")
            .send()
            .await?;
        ensure!(answer.status().is_success(), "{path}: {}", answer.status());
        let bytes = answer.bytes().await?.len();
        Ok(Read {
            millis: started.elapsed().as_secs_f64() * 1000.0,
            bytes,
        })
    }

    async fn json(&self, path: &str) -> anyhow::Result<J> {
        let answer = self
            .http
            .get(format!("{}/api/web{path}", self.base))
            .header("cookie", &self.cookie)
            .send()
            .await?;
        ensure!(answer.status().is_success(), "{path}: {}", answer.status());
        Ok(answer.json().await?)
    }

    /// Change an issue through the public API, which leaves the web API's workspace in memory
    /// behind, as a change by the desktop app or an agent does.
    async fn write_elsewhere(&self, ws: Uuid, issue: Uuid, priority: usize) -> anyhow::Result<()> {
        let token = self.cookie.split_once('=').context("no token")?.1;
        let answer = self
            .http
            .patch(format!("{}/api/v1/issues/{issue}", self.base))
            .bearer_auth(token)
            .json(&json!({ "workspace": ws, "priority": priority }))
            .send()
            .await?;
        ensure!(answer.status().is_success(), "write: {}", answer.status());
        Ok(())
    }

    /// Statements run and requests answered so far for `route`.
    async fn statements(&self, route: &str) -> anyhow::Result<(f64, f64)> {
        let text = self
            .http
            .get(format!("{}/metrics", self.base))
            .send()
            .await?
            .text()
            .await?;
        let value = |suffix: &str| {
            text.lines()
                .filter(|l| {
                    l.starts_with(&format!("tracklet_http_db_queries_{suffix}{{"))
                        && l.contains("method=\"GET\"")
                        && l.contains(&format!("route=\"{route}\""))
                })
                .filter_map(|l| l.rsplit(' ').next()?.parse::<f64>().ok())
                .sum::<f64>()
        };
        Ok((value("sum"), value("count")))
    }
}

struct Route {
    name: &'static str,
    /// As the server names it in its metrics and the budget file.
    pattern: &'static str,
    path: String,
}

async fn routes(web: &Web) -> anyhow::Result<(Uuid, Uuid, Vec<Route>)> {
    let session = web.json("/session").await?;
    let ws: Uuid = session["workspaces"][0]["id"]
        .as_str()
        .context("no workspace")?
        .parse()?;
    let directory = web.json(&format!("/workspaces/{ws}/directory")).await?;
    let me = directory["me"]["user_id"]
        .as_str()
        .context("no user")?
        .to_string();
    let team = directory["teams"][0]["id"]
        .as_str()
        .context("no team")?
        .to_string();
    let list = web
        .json(&format!("/workspaces/{ws}/issues?assignee={me}&limit=50"))
        .await?;
    let issue: Uuid = list["items"][0]["id"]
        .as_str()
        .context("the signed-in person has no issue")?
        .parse()?;
    let at = |rest: &str| format!("/workspaces/{ws}{rest}");
    let route = |name, pattern, path| Route {
        name,
        pattern,
        path,
    };
    Ok((
        ws,
        issue,
        vec![
            route("session", "/api/web/session", "/session".into()),
            route(
                "directory",
                "/api/web/workspaces/{ws}/directory",
                at("/directory"),
            ),
            route(
                "my issues",
                "/api/web/workspaces/{ws}/issues",
                at(&format!("/issues?assignee={me}")),
            ),
            route(
                "team issues",
                "/api/web/workspaces/{ws}/issues",
                at(&format!("/issues?team={team}")),
            ),
            route(
                "issue page",
                "/api/web/workspaces/{ws}/issues/{issue}",
                at(&format!("/issues/{issue}")),
            ),
            route("inbox", "/api/web/workspaces/{ws}/inbox", at("/inbox")),
            route(
                "projects",
                "/api/web/workspaces/{ws}/projects",
                at("/projects"),
            ),
            route(
                "records",
                "/api/web/workspaces/{ws}/records/{model}",
                at("/records/view"),
            ),
        ],
    ))
}

async fn side_by_side(web: &Web, name: &str, path: &str, o: &Options) -> anyhow::Result<()> {
    println!("\n| {name}: readers side by side | p50 ms | p95 ms | reads/s |");
    println!("|---|---|---|---|");
    for &readers in &o.side_by_side {
        let started = Instant::now();
        let tasks = (0..readers).map(|_| {
            let web = web.clone();
            let path = path.to_string();
            let samples = o.samples;
            tokio::spawn(async move {
                let mut millis = Vec::with_capacity(samples);
                for _ in 0..samples {
                    millis.push(web.read(&path).await?.millis);
                }
                anyhow::Ok(millis)
            })
        });
        let mut millis = Vec::new();
        for task in futures::future::join_all(tasks).await {
            millis.extend(task??);
        }
        let seconds = started.elapsed().as_secs_f64();
        println!(
            "| {readers} | {:.1} | {:.1} | {:.0} |",
            percentile(&mut millis, 0.5),
            percentile(&mut millis, 0.95),
            millis.len() as f64 / seconds,
        );
    }
    Ok(())
}

pub async fn run(o: Options) -> anyhow::Result<()> {
    let web = Web::sign_in(&o.base, &o.email).await?;
    let (ws, issue, routes) = routes(&web).await?;
    let budgets: Option<J> = match &o.budgets {
        Some(path) => Some(serde_json::from_str(&std::fs::read_to_string(path)?)?),
        None => None,
    };
    let mut over = Vec::new();

    println!("| read | p50 ms | p95 ms | bytes (gzip) | statements |");
    println!("|---|---|---|---|---|");
    for r in &routes {
        // The first read may load or catch up the workspace.
        web.read(&r.path).await?;
        let before = web.statements(r.pattern).await?;
        let mut millis = Vec::with_capacity(o.samples);
        let mut bytes = 0;
        for _ in 0..o.samples {
            let read = web.read(&r.path).await?;
            millis.push(read.millis);
            bytes = read.bytes;
        }
        let after = web.statements(r.pattern).await?;
        let each = (after.0 - before.0) / (after.1 - before.1).max(1.0);
        println!(
            "| {} | {:.1} | {:.1} | {bytes} | {each:.1} |",
            r.name,
            percentile(&mut millis, 0.5),
            percentile(&mut millis, 0.95),
        );
        let allowed = budgets
            .as_ref()
            .and_then(|b| b["statements"][r.pattern].as_f64());
        if let Some(allowed) = allowed
            && each > allowed + 0.01
        {
            over.push(format!(
                "{}: {each:.1} statements, {allowed} allowed",
                r.name
            ));
        }
    }

    // The list shows what building an answer costs side by side; the records read has next to
    // nothing to build, so it shows what the readers wait for.
    for name in ["my issues", "records"] {
        let path = &routes
            .iter()
            .find(|r| r.name == name)
            .context("no such read")?
            .path;
        side_by_side(&web, name, path, &o).await?;
    }

    // The first read after a change made elsewhere catches the workspace up.
    let page = format!("/workspaces/{ws}/issues/{issue}");
    let pattern = "/api/web/workspaces/{ws}/issues/{issue}";
    let before = web.statements(pattern).await?;
    let mut millis = Vec::new();
    for i in 0..o.samples {
        web.write_elsewhere(ws, issue, i % 4).await?;
        millis.push(web.read(&page).await?.millis);
    }
    let after = web.statements(pattern).await?;
    println!("\n| first read after a change elsewhere | p50 ms | p95 ms | statements |");
    println!("|---|---|---|---|");
    println!(
        "| issue page | {:.1} | {:.1} | {:.1} |",
        percentile(&mut millis, 0.5),
        percentile(&mut millis, 0.95),
        (after.0 - before.0) / (after.1 - before.1).max(1.0),
    );

    ensure!(over.is_empty(), "over budget:\n{}", over.join("\n"));
    Ok(())
}
