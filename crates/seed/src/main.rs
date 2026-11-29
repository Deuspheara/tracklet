//! Demo workspace seeder: feeds the deterministic dataset from `lib.rs` (3 teams, 25 users, 2 agents,
//! 10,000 issues, projects, cycles, labels and comments) through the engine into Postgres.
use bus::{Bus, NullBus};
use clap::Parser;
use model::*;
use protocol::*;
use seed::{GenOpts, det, generate};
use std::sync::Arc;
use sync_server::testkit::{system_ctx, tx, user_ops_with_email};
use sync_server::{Engine, PgStore, SystemClock, default_team_ops};
use uuid::Uuid;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = 10_000)]
    issues: usize,
    #[arg(long, default_value_t = 3000)]
    comments: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Drop all existing data first.
    #[arg(long)]
    reset: bool,
    /// Write ids and tokens here for the demo scripts / benches.
    #[arg(long, default_value = ".seed.json")]
    out: String,
}

async fn run(e: &Engine, ws: Uuid, actor: Uuid, ops: Vec<Op>) -> anyhow::Result<()> {
    for chunk in ops.chunks(150) {
        match e.mutate(&system_ctx(ws, actor), tx(chunk.to_vec())).await? {
            ServerMsg::Ack { .. } => {}
            ServerMsg::Nack { error, .. } => anyhow::bail!("seed rejected: {error}"),
            _ => anyhow::bail!("unexpected reply"),
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a = Args::parse();
    let cfg = server::config::Config::from_env();
    let pg = sqlx::postgres::PgPoolOptions::new()
        .max_connections(8)
        .connect(&cfg.database_url)
        .await?;
    sqlx::migrate!("../../migrations").run(&pg).await?;
    // A database named `tracklet_hq` holds real work: never wipe or seed it.
    anyhow::ensure!(
        !cfg.database_url.contains("tracklet_hq"),
        "refusing to seed the tracklet_hq database; unset DATABASE_URL to seed the demo"
    );
    if a.reset {
        sqlx::query!("TRUNCATE entities, entity_refs, sync_actions, applied_txs, counters, workspace_sync_state, snapshots, invitations, workspace_members, workspaces_index, api_tokens, magic_links, accounts CASCADE").execute(&pg).await?;
    }
    let bus: Arc<dyn Bus> = match &cfg.nats_url {
        Some(u) => Arc::new(bus::NatsBus::connect(u).await?),
        None => Arc::new(NullBus),
    };
    let store = PgStore::new(pg.clone());
    let engine = Engine::new(Arc::new(store), bus, Arc::new(SystemClock));
    let ws = det("workspace");
    let now = engine.clock.now_ms();
    if sqlx::query!(
        "SELECT 1 AS one FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(&pg)
    .await?
    .is_some()
    {
        anyhow::bail!("demo workspace already exists; run with --reset");
    }
    let d = generate(GenOpts {
        issues: a.issues,
        comments: a.comments,
        seed: a.seed,
        now,
    });
    let (teams, people, team_members) = (&d.teams, &d.people, &d.team_members);
    for p in people {
        sqlx::query!(
            "INSERT INTO accounts (id, email, name, kind) VALUES ($1,$2,$3,$4)",
            p.id,
            p.email,
            p.name,
            p.kind as i16
        )
        .execute(&pg)
        .await?;
        sqlx::query!(
            "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
            ws,
            p.id
        )
        .execute(&pg)
        .await?;
    }
    sqlx::query!(
        "INSERT INTO workspaces_index (workspace_id, slug, name) VALUES ($1,'demo','Demo Workspace')",
        ws
    )
    .execute(&pg)
    .await?;
    let owner = people[0].id;

    let mut ops = vec![Op::Insert {
        model: ModelKind::Workspace,
        id: ws,
        fields: Workspace {
            id: ws,
            name: "Demo Workspace".into(),
            slug: "demo".into(),
            created_at: now,
        }
        .to_fields(),
    }];
    for p in people {
        // team memberships are created with the teams below; here only user + workspace membership
        ops.append(&mut user_ops_with_email(
            p.id,
            &p.name,
            &p.email,
            p.kind,
            p.role,
            &[],
        ));
    }
    run(&engine, ws, owner, ops).await?;
    for (t, (tid, name, key)) in teams.iter().enumerate() {
        run(
            &engine,
            ws,
            owner,
            default_team_ops(*tid, name, key, now, &team_members[t]),
        )
        .await?;
    }
    run(&engine, ws, owner, d.catalog_ops.clone()).await?;
    run(&engine, ws, owner, d.issue_ops.clone()).await?;
    run(&engine, ws, owner, d.comment_ops.clone()).await?;
    let created = d.issue_ops.len();

    // agent tokens
    let mut tokens = vec![];
    for i in 0..2 {
        let id = people[25 + i].id;
        let tok = server::state::new_token("agt");
        sqlx::query!(
            "INSERT INTO api_tokens (token_hash, account_id, workspace_id, kind, scopes, name) VALUES ($1,$2,$3,'agent','read write comment',$4)",
            server::state::hash_token(&tok),
            id,
            ws,
            people[25 + i].name
        )
        .execute(&pg)
        .await?;
        tokens.push(serde_json::json!({"agent_id": id, "name": people[25 + i].name, "token": tok}));
    }
    let out = serde_json::json!({
        "workspace_id": ws, "owner_email": people[0].email, "admin_email": people[1].email, "member_emails": people.iter().skip(2).take(5).map(|p| p.email.clone()).collect::<Vec<_>>(),
        "teams": teams.iter().map(|t| serde_json::json!({"id": t.0, "key": t.2})).collect::<Vec<_>>(), "agents": tokens, "issues": created,
    });
    std::fs::write(&a.out, serde_json::to_string_pretty(&out)?)?;
    println!(
        "seeded workspace {ws}: {} teams, {} users + 2 agents, {created} issues, {} comments → {}",
        teams.len(),
        people.len() - 2,
        a.comments,
        a.out
    );
    println!(
        "sign in as {} (DEV_AUTH=1 enables dev-login)",
        people[0].email
    );
    Ok(())
}
