use bench::*;
use clap::{Parser, Subcommand};
use model::*;
use rand::RngExt;
use std::time::{Duration, Instant};
use sync_client::runtime::*;
use sync_client::*;
use uuid::Uuid;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value = "http://localhost:8080")]
    url: String,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Bootstrap time, cold start from SQLite, and cross-client propagation latency.
    Latency {
        #[arg(long, default_value_t = 300)]
        samples: usize,
        /// Baseline RTT (ms) of the path being measured, used to print the budget.
        #[arg(long, default_value_t = 0)]
        rtt_ms: u64,
        #[arg(long, default_value = "ada0@demo.test")]
        writer: String,
        #[arg(long, default_value = "alan1@demo.test")]
        reader: String,
    },
    /// Two headless clients through toxiproxy profiles; asserts convergence and latency budgets.
    Chaos {
        /// 3g | lossy | outage | flap | baseline | all
        #[arg(long, default_value = "all")]
        profile: String,
        #[arg(long, default_value = "http://localhost:8474")]
        toxiproxy: String,
        #[arg(long, default_value = "tracklet")]
        proxy: String,
        #[arg(long, default_value = "ada0@demo.test")]
        writer: String,
        #[arg(long, default_value = "alan1@demo.test")]
        reader: String,
        #[arg(long, default_value_t = 30)]
        outage_secs: u64,
    },
    /// The browser app's API on a seeded workspace: latency, bytes and statements per read.
    Web {
        #[arg(long, default_value_t = 100)]
        samples: usize,
        #[arg(long, default_value = "ada0@demo.test")]
        email: String,
        /// Readers side by side, one run for each number.
        #[arg(long, value_delimiter = ',', default_value = "1,8,32")]
        side_by_side: Vec<usize>,
        /// Fail when a read runs more statements than this file allows.
        #[arg(long)]
        budgets: Option<String>,
    },
    /// Mutation latency under write load across many workspaces.
    Load {
        #[arg(long, default_value_t = 50)]
        workspaces: usize,
        #[arg(long, default_value_t = 200)]
        writes_per_sec: usize,
        #[arg(long, default_value_t = 15)]
        seconds: u64,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
    // `OTLP_ENDPOINT=http://localhost:4317` exports the client spans (`sync.client.tx` / `.delta`).
    let endpoint = std::env::var("OTLP_ENDPOINT").ok();
    let otel = endpoint
        .as_deref()
        .and_then(|ep| telemetry::otlp_layer(ep, "tracklet-bench"));
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn,sync_client=debug".into()))
        .with(otel)
        .init();
    let r = run().await;
    if endpoint.is_some() {
        let _ = tokio::task::spawn_blocking(telemetry::shutdown).await;
    }
    r
}

async fn run() -> anyhow::Result<()> {
    let a = Args::parse();
    let http = reqwest::Client::new();
    match a.cmd {
        Cmd::Latency {
            samples,
            rtt_ms,
            writer,
            reader,
        } => latency(&a.url, &http, samples, rtt_ms, &writer, &reader).await,
        Cmd::Chaos {
            profile,
            toxiproxy,
            proxy,
            writer,
            reader,
            outage_secs,
        } => {
            chaos(
                &a.url,
                &http,
                &toxiproxy,
                &proxy,
                &profile,
                &writer,
                &reader,
                outage_secs,
            )
            .await
        }
        Cmd::Web {
            samples,
            email,
            side_by_side,
            budgets,
        } => {
            web::run(web::Options {
                base: a.url,
                email,
                samples,
                side_by_side,
                budgets,
            })
            .await
        }
        Cmd::Load {
            workspaces,
            writes_per_sec,
            seconds,
        } => load(&a.url, &http, workspaces, writes_per_sec, seconds).await,
    }
}

async fn latency(
    base: &str,
    http: &reqwest::Client,
    samples: usize,
    rtt: u64,
    writer: &str,
    reader: &str,
) -> anyhow::Result<()> {
    let wa = dev_login(http, base, writer).await?;
    let wb = dev_login(http, base, reader).await?;
    let ws = first_workspace(http, base, &wa.token).await?;
    let dir = std::env::temp_dir().join(format!("tracklet-bench-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir)?;
    let store = |n: &str| -> Box<dyn LocalStore> {
        Box::new(store_sqlite::SqliteStore::open(dir.join(n), ws).expect("sqlite"))
    };

    let t0 = Instant::now();
    let a = start_client(base, &wa, ws, Some(store("a.sqlite"))).await;
    assert!(
        a.wait_quiescent(Duration::from_secs(60)).await,
        "writer never became live"
    );
    let boot = t0.elapsed();
    let rows = a.with_core(|c| c.pool.len(ModelKind::Issue));
    println!(
        "bootstrap to live: {:.0} ms ({} issues, {} bootstraps)",
        boot.as_secs_f64() * 1000.0,
        rows,
        a.status().bootstraps
    );
    let b = start_client(base, &wb, ws, Some(store("b.sqlite"))).await;
    assert!(
        b.wait_quiescent(Duration::from_secs(60)).await,
        "reader never became live"
    );

    // issues visible to both
    let candidates: Vec<Uuid> = b.with_core(|c| {
        c.pool
            .all(ModelKind::Issue)
            .map(|r| r.id)
            .take(500)
            .collect()
    });
    let mut lat = vec![];
    let mut missed = 0;
    for i in 0..samples {
        let id = candidates[rand::rng().random_range(0..candidates.len())];
        match measure_propagation(&a, &b, id, 30_000 + i as i64, Duration::from_secs(10)).await {
            Some(ms) => lat.push(ms),
            None => missed += 1,
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let (p50, p95, p99) = (
        percentile(&mut lat.clone(), 0.5),
        percentile(&mut lat.clone(), 0.95),
        percentile(&mut lat, 0.99),
    );
    let budget = if rtt == 0 { 50.0 } else { rtt as f64 + 60.0 };
    println!(
        "propagation over {samples} edits (missed {missed}): p50 {p50:.1} ms  p95 {p95:.1} ms  p99 {p99:.1} ms  | budget p95 < {budget:.0} ms → {}",
        if p95 < budget && missed == 0 {
            "PASS"
        } else {
            "FAIL"
        }
    );
    let (sa, sb) = (a.status(), b.status());
    println!(
        "client-observed commit→applied latency (reader): p50 {:?} ms p95 {:?} ms; writer pending {}",
        sb.p50_ms, sb.p95_ms, sa.pending
    );
    a.shutdown();
    b.shutdown();

    // cold start from the local database
    tokio::time::sleep(Duration::from_millis(300)).await;
    let t = Instant::now();
    let a2 = start_client(base, &wa, ws, Some(store("a.sqlite"))).await;
    let hydrated = t.elapsed();
    let n = a2.with_core(|c| c.pool.len(ModelKind::Issue));
    println!(
        "cold start (hydrate {n} issues from SQLite): {:.0} ms",
        hydrated.as_secs_f64() * 1000.0
    );
    let t = Instant::now();
    assert!(a2.wait_quiescent(Duration::from_secs(30)).await);
    println!(
        "…and caught up over WebSocket in {:.0} ms (resumed from cursor, {} bootstraps)",
        t.elapsed().as_secs_f64() * 1000.0,
        a2.status().bootstraps
    );
    a2.shutdown();
    if p95 >= budget || missed > 0 {
        std::process::exit(1);
    }
    Ok(())
}

async fn load(
    base: &str,
    http: &reqwest::Client,
    workspaces: usize,
    wps: usize,
    seconds: u64,
) -> anyhow::Result<()> {
    // One owner per workspace; each client sends transactions over its own WebSocket.
    let run = Uuid::now_v7().simple().to_string();
    let mut clients = vec![];
    for i in 0..workspaces {
        let s = dev_login(http, base, &format!("load{i}-{run}@bench.test")).await?;
        let w: serde_json::Value = http.post(format!("{base}/workspaces")).bearer_auth(&s.token).json(&serde_json::json!({"name": format!("Load {i}"), "slug": format!("load-{run}-{i}")})).send().await?.json().await?;
        let ws: Uuid = w["id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("{w}"))?
            .parse()?;
        let h = start_client(base, &s, ws, None).await;
        assert!(h.wait_quiescent(Duration::from_secs(30)).await);
        clients.push((h, ws, s.account));
    }
    println!("{workspaces} workspaces ready; driving {wps} writes/s for {seconds}s");
    let interval = Duration::from_secs_f64(1.0 / wps as f64);
    let end = Instant::now() + Duration::from_secs(seconds);
    let lat = std::sync::Arc::new(std::sync::Mutex::new(Vec::<f64>::new()));
    let mut watchers = vec![];
    let mut tick = tokio::time::interval(interval);
    let mut n = 0usize;
    while Instant::now() < end {
        tick.tick().await;
        let (h, _ws, user) = &clients[n % workspaces];
        n += 1;
        let (team, state) = h.with_core(|c| {
            let t = c.pool.all(ModelKind::Team).next().map(|r| r.id).unwrap();
            let s = c
                .pool
                .by_index(ModelKind::WorkflowState, "team_id", t)
                .next()
                .map(|r| r.id)
                .unwrap();
            (t, s)
        });
        let id = Uuid::now_v7();
        let mut f = Issue {
            id,
            team_id: team,
            number: 0,
            title: format!("load {n}"),
            description: LoroBytes::default(),
            state_id: state,
            priority: 1,
            assignee_id: None,
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key: fracindex::first(),
            creator_id: *user,
            created_at: 0,
            archived_at: None,
        }
        .to_fields();
        f.insert("id".into(), Value::Id(id));
        let t0 = Instant::now();
        let tx = h
            .with_core(|c| {
                c.mutate(
                    vec![protocol::Op::Insert {
                        model: ModelKind::Issue,
                        id,
                        fields: f,
                    }],
                    now_ms(),
                )
            })
            .unwrap();
        let (h2, lat2) = (h.clone(), lat.clone());
        watchers.push(tokio::spawn(async move {
            // confirmed = acked and its delta applied (the client dropped it from the outbox)
            while h2.with_core(|c| c.pending_txs().any(|p| p.tx.tx_id == tx)) {
                tokio::time::sleep(Duration::from_micros(500)).await;
            }
            lat2.lock()
                .unwrap()
                .push(t0.elapsed().as_secs_f64() * 1000.0);
        }));
    }
    for w in watchers {
        let _ = w.await;
    }
    let mut lat = lat.lock().unwrap().clone();
    let sent_len = lat.len();
    let (p50, p95, p99) = (
        percentile(&mut lat.clone(), 0.5),
        percentile(&mut lat.clone(), 0.95),
        percentile(&mut lat, 0.99),
    );
    println!(
        "{} writes: end-to-end confirm latency p50 {p50:.1} ms p95 {p95:.1} ms p99 {p99:.1} ms (budget: server-side mutation p99 < 25 ms; see /metrics tracklet_mutation_seconds)",
        sent_len
    );
    for (h, _, _) in &clients {
        h.shutdown();
    }
    let m = http
        .get(format!("{base}/metrics"))
        .send()
        .await?
        .text()
        .await
        .unwrap_or_default();
    for l in m.lines().filter(|l| {
        l.starts_with("tracklet_mutation_seconds{")
            || l.starts_with("tracklet_mutation_seconds_count")
    }) {
        println!("{l}");
    }
    Ok(())
}

// ---------------------------------------------------------------- chaos

struct Tox {
    http: reqwest::Client,
    base: String,
    proxy: String,
}
impl Tox {
    async fn reset(&self) {
        let _ = self.http.post(format!("{}/reset", self.base)).send().await;
        self.enable(true).await;
    }
    async fn enable(&self, on: bool) {
        let _ = self
            .http
            .post(format!("{}/proxies/{}", self.base, self.proxy))
            .json(&serde_json::json!({"enabled": on}))
            .send()
            .await;
    }
    async fn toxic(
        &self,
        name: &str,
        kind: &str,
        stream: &str,
        toxicity: f64,
        attrs: serde_json::Value,
    ) {
        let r = self.http.post(format!("{}/proxies/{}/toxics", self.base, self.proxy)).json(&serde_json::json!({"name": name, "type": kind, "stream": stream, "toxicity": toxicity, "attributes": attrs})).send().await;
        if let Ok(r) = r
            && !r.status().is_success()
        {
            eprintln!("toxic {name}: {}", r.text().await.unwrap_or_default());
        }
    }
    async fn latency(&self, ms: u64, jitter: u64) {
        for (n, s) in [("lat_up", "upstream"), ("lat_down", "downstream")] {
            self.toxic(
                n,
                "latency",
                s,
                1.0,
                serde_json::json!({"latency": ms, "jitter": jitter}),
            )
            .await;
        }
    }
}

/// B's rows must equal A's (A sees a superset: owner vs member).
fn converged(a: &SyncHandle, b: &SyncHandle) -> bool {
    let rows_b: Vec<Row> = b.with_core(|c| c.pool.dump());
    // Only rows both users may see (private rows such as notifications differ by design).
    let ok = a.with_core(|c| {
        rows_b
            .iter()
            .filter(|r| r.groups.iter().any(|g| c.groups.contains(g)))
            .all(|r| c.pool.get(r.model, r.id).is_some_and(|x| rows_equal(x, r)))
    });
    ok && a.with_core(|c| c.pending_count()) == 0 && b.with_core(|c| c.pending_count()) == 0
}

/// Scalar fields must match exactly; rich text compares by content (Loro bytes can differ).
fn rows_equal(a: &Row, b: &Row) -> bool {
    a.fields.len() == b.fields.len()
        && a.fields.iter().all(|(k, v)| match (v, b.fields.get(k)) {
            (Value::Bytes(x), Some(Value::Bytes(y))) => {
                richtext::to_plain(x) == richtext::to_plain(y)
            }
            (v, Some(w)) => v == w,
            _ => false,
        })
}

async fn wait_converged(a: &SyncHandle, b: &SyncHandle, secs: u64) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        a.pump();
        b.pump();
        if converged(a, b) {
            return Some(t.elapsed().as_secs_f64());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

/// Both clients edit random shared issues concurrently; returns edits made.
async fn edit_burst(a: &SyncHandle, b: &SyncHandle, ids: &[Uuid], n: usize, base: i64) -> usize {
    for i in 0..n {
        let (h, v) = if i % 2 == 0 {
            (a, base + i as i64)
        } else {
            (b, base + 100_000 + i as i64)
        };
        let id = ids[rand::rng().random_range(0..ids.len())];
        let mut f = Fields::new();
        f.insert(
            if i % 3 == 0 { "estimate" } else { "due_date" }.into(),
            Value::Int(v % 9_000 + 1),
        );
        let _ = h.with_core(|c| c.mutate_coalesced(ModelKind::Issue, id, f, now_ms()));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    n
}

#[allow(clippy::too_many_arguments)]
async fn chaos(
    base: &str,
    http: &reqwest::Client,
    tox: &str,
    proxy: &str,
    profile: &str,
    writer: &str,
    reader: &str,
    outage: u64,
) -> anyhow::Result<()> {
    let t = Tox {
        http: http.clone(),
        base: tox.to_string(),
        proxy: proxy.to_string(),
    };
    t.reset().await;
    // log in and bootstrap on the direct path (the budget is about steady state, not first load)
    let direct = std::env::var("DIRECT_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let (wa, wb) = (
        dev_login(http, &direct, writer).await?,
        dev_login(http, &direct, reader).await?,
    );
    let ws = first_workspace(http, &direct, &wa.token).await?;
    let a = start_client(base, &wa, ws, None).await;
    let b = start_client(base, &wb, ws, None).await;
    anyhow::ensure!(
        a.wait_quiescent(Duration::from_secs(120)).await
            && b.wait_quiescent(Duration::from_secs(120)).await,
        "clients did not go live through the proxy"
    );
    let ids: Vec<Uuid> = b.with_core(|c| {
        c.pool
            .all(ModelKind::Issue)
            .map(|r| r.id)
            .take(300)
            .collect()
    });
    let profiles: Vec<&str> = if profile == "all" {
        vec!["baseline", "3g", "lossy", "outage", "flap"]
    } else {
        vec![profile]
    };
    let mut failed = false;
    let mut seq = 1_000i64;
    for p in profiles {
        t.reset().await;
        let (mut rtt, mut extra) = (0u64, 60u64);
        match p {
            "baseline" => {}
            "3g" => {
                t.latency(75, 10).await;
                for (n, s) in [("bw_up", "upstream"), ("bw_down", "downstream")] {
                    t.toxic(n, "bandwidth", s, 1.0, serde_json::json!({"rate": 90}))
                        .await;
                }
                rtt = 150;
            }
            "lossy" => {
                // toxiproxy cannot drop TCP segments; approximate 1% loss with delay plus resets
                t.latency(75, 10).await;
                rtt = 150;
                extra = 60;
            }
            "outage" | "flap" => {}
            other => anyhow::bail!("unknown profile {other}"),
        }
        println!("── profile {p} (rtt {rtt} ms)");
        // steady-state propagation under the profile
        let mut lat = vec![];
        if matches!(p, "baseline" | "3g" | "lossy") {
            let n = if p == "3g" { 60 } else { 100 };
            for i in 0..n {
                seq += 1;
                if p == "lossy" && i == 50 {
                    // a reset: the connection dies, clients reconnect with their cursor
                    t.toxic(
                        "reset",
                        "reset_peer",
                        "downstream",
                        1.0,
                        serde_json::json!({"timeout": 1}),
                    )
                    .await;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let _ = t
                        .http
                        .delete(format!("{}/proxies/{}/toxics/reset", t.base, t.proxy))
                        .send()
                        .await;
                    a.network_changed();
                    b.network_changed();
                }
                let id = ids[rand::rng().random_range(0..ids.len())];
                if let Some(ms) =
                    measure_propagation(&a, &b, id, seq, Duration::from_secs(20)).await
                {
                    lat.push(ms);
                } else {
                    println!("   edit {i} not seen within 20 s");
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let (p50, p95) = (
                percentile(&mut lat.clone(), 0.5),
                percentile(&mut lat, 0.95),
            );
            let budget = if rtt == 0 { 50.0 } else { (rtt + extra) as f64 };
            let ok = p95 < budget;
            failed |= !ok;
            println!(
                "   propagation p50 {p50:.0} ms p95 {p95:.0} ms (budget p95 < {budget:.0} ms) → {}",
                if ok { "PASS" } else { "FAIL" }
            );
        }
        if p == "outage" {
            t.enable(false).await;
            println!("   proxy down for {outage}s; both clients keep editing offline");
            let edits = edit_burst(&a, &b, &ids, 500, seq).await;
            seq += 10_000;
            tokio::time::sleep(Duration::from_secs(outage)).await;
            println!(
                "   offline: A pending {}, B pending {} ({edits} edits)",
                a.status().pending,
                b.status().pending
            );
            t.enable(true).await;
            a.network_changed(); // the OS reports the network is back
            b.network_changed();
        }
        if p == "flap" {
            let end = Instant::now() + Duration::from_secs(20);
            let mut up = true;
            while Instant::now() < end {
                edit_burst(&a, &b, &ids, 10, seq).await;
                seq += 100;
                up = !up;
                t.enable(up).await;
                if up {
                    a.network_changed();
                    b.network_changed();
                }
                tokio::time::sleep(Duration::from_millis(rand::rng().random_range(800..2200)))
                    .await;
            }
            t.enable(true).await;
            a.network_changed();
            b.network_changed();
        }
        t.reset().await;
        a.network_changed();
        b.network_changed();
        let conv = wait_converged(&a, &b, 60).await;
        match conv {
            Some(s) => {
                let ok = !matches!(p, "outage") || s < 2.0;
                failed |= !ok;
                println!(
                    "   converged {s:.2}s after the network recovered, A pending {}, B pending {} → {}",
                    a.status().pending,
                    b.status().pending,
                    if ok { "PASS" } else { "FAIL (budget < 2 s)" }
                );
            }
            None => {
                failed = true;
                println!(
                    "   DID NOT CONVERGE → FAIL (A pending {}, B pending {})",
                    a.status().pending,
                    b.status().pending
                );
            }
        }
    }
    println!(
        "reconnects: A {} B {}; last errors: {:?} / {:?}",
        a.status().reconnects,
        b.status().reconnects,
        a.status().last_error,
        b.status().last_error
    );
    a.shutdown();
    b.shutdown();
    t.reset().await;
    if failed {
        std::process::exit(1);
    }
    println!("chaos: all profiles converged within budget");
    Ok(())
}
