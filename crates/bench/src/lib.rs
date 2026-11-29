//! Headless clients for latency benchmarks and chaos runs, and the web API scenario (`web`).
pub mod web;

use model::*;
use protocol::*;
use serde_json::json;
use std::time::{Duration, Instant};
use sync_client::runtime::*;
use sync_client::*;
use uuid::Uuid;

pub struct Session {
    pub token: String,
    pub account: Uuid,
}

pub async fn dev_login(http: &reqwest::Client, base: &str, email: &str) -> anyhow::Result<Session> {
    let r: serde_json::Value = http
        .post(format!("{base}/auth/dev-login"))
        .json(&json!({"email": email}))
        .send()
        .await?
        .json()
        .await?;
    Ok(Session {
        token: r["session_token"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("login failed: {r}"))?
            .to_string(),
        account: r["account_id"].as_str().unwrap().parse()?,
    })
}

pub async fn first_workspace(
    http: &reqwest::Client,
    base: &str,
    token: &str,
) -> anyhow::Result<Uuid> {
    let r: serde_json::Value = http
        .get(format!("{base}/me"))
        .bearer_auth(token)
        .send()
        .await?
        .json()
        .await?;
    Ok(r["workspaces"][0]["id"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("no workspace: {r}"))?
        .parse()?)
}

pub async fn start_client(
    base: &str,
    s: &Session,
    ws: Uuid,
    store: Option<Box<dyn LocalStore>>,
) -> SyncHandle {
    let cfg = RuntimeConfig {
        base_url: base.to_string(),
        token: s.token.clone(),
        workspace_id: ws,
        user_id: s.account,
        client_id: Uuid::now_v7(),
        immediate: true,
        codec: Codec::default(),
    };
    SyncHandle::start(cfg, store).await
}

pub fn percentile(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p).round() as usize]
}

/// Order-independent fingerprint of everything a client holds (for convergence checks).
pub fn fingerprint(h: &SyncHandle) -> (usize, u64) {
    h.with_core(|c| {
        let rows = c.pool.dump();
        let mut hash = 0xcbf29ce484222325u64;
        for r in &rows {
            for b in rmp_bytes(r) {
                hash ^= b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        (rows.len(), hash)
    })
}
fn rmp_bytes(r: &Row) -> Vec<u8> {
    format!("{:?}{:?}{:?}", r.model, r.id, r.fields).into_bytes()
}

/// Edit one issue's `due_date` on `writer` and measure how long until `reader` shows it.
pub async fn measure_propagation(
    writer: &SyncHandle,
    reader: &SyncHandle,
    issue: Uuid,
    value: i64,
    timeout: Duration,
) -> Option<f64> {
    let t0 = Instant::now();
    let mut f = Fields::new();
    f.insert("due_date".into(), Value::Int(value));
    writer
        .with_core(|c| {
            c.mutate(
                vec![Op::Update {
                    model: ModelKind::Issue,
                    id: issue,
                    fields: f,
                }],
                now_ms(),
            )
        })
        .ok()?;
    loop {
        let seen = reader.with_core(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .map(|r| r.get("due_date") == Some(&Value::Int(value)))
                .unwrap_or(false)
        });
        if seen {
            return Some(t0.elapsed().as_secs_f64() * 1000.0);
        }
        if t0.elapsed() > timeout {
            return None;
        }
        tokio::time::sleep(Duration::from_micros(500)).await;
    }
}
