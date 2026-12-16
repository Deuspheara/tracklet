//! Commands for whoever runs the server, instead of serving:
//! `--adopt-workspace --into <slug> [--from <slug>] [--apply]` brings a workspace of the database
//! named by `SOURCE_DATABASE_URL` into workspace `<slug>` (stop the server first);
//! `--agent-token <slug> <name>` makes the agent `<name>` (once per name: one agent for each bot)
//! and prints a new token for it;
//! `--format-markdown <slug> [--apply]` turns descriptions and comments stored as unformatted
//! markdown into headings, lists and marks;
//! `--import linear <slug>` or `--import github <slug> <owner/repo> --team <KEY>` brings another
//! tracker's issues in (`import`), with the key in `LINEAR_API_KEY` / `GITHUB_TOKEN`, saying what
//! it would add until given `--apply`; `--save <file>` keeps what was read, `--from <file>`
//! imports such a file instead of reading the source;
//! `--erase-account <email> [--apply]` erases a person who asked for it (`erase`), saying what
//! would go until given `--apply`;
//! `--disable-second-factor <email>` turns two-step verification off for someone who lost both the
//! authenticator app and the recovery codes (check who is asking first);
//! `--erase-workspace <slug> [--apply] [--force]` deletes a workspace and everything in it
//! (`erase_workspace`), saying what would go until given `--apply`; one with more than one person
//! in it only with `--force`;
//! `--restart-syncs` ends every connection's workflow and has it start again, after a restore;
//! `--vault-reseal` seals every kept token again under the vault's newest key (ADR 0031);
//! `--connect-token <slug> <provider>` connects workspace `<slug>` with a token read from standard
//! input (GitLab's read-only personal access token), so it never appears in a command line;
//! `--oauth-client <name> <redirect>...` registers an automation platform's OAuth client (its
//! id and secret are printed once) and `--oauth-clients` lists them, secrets never.
//!
//! Owns: `run`. Entry point: called by `main`. Not allowed: serving requests.
use crate::auth::{add_agent, issue_agent_token};
use crate::authz::is_owner;
use crate::state::AppState;
use model::*;
use protocol::Op;
use sqlx::PgPool;
use std::collections::HashMap;
use sync_server::{Adoption, PgStore, Store};
use sync_server::{testkit::system_ctx, transaction as tx};
use uuid::Uuid;

pub const ADOPT: &str = "--adopt-workspace";
pub const AGENT: &str = "--agent-token";
pub const FORMAT: &str = "--format-markdown";
pub const IMPORT: &str = "--import";
pub const ERASE: &str = "--erase-account";
pub const SECOND_FACTOR_OFF: &str = "--disable-second-factor";
pub const ERASE_WORKSPACE: &str = "--erase-workspace";
pub const REVIEW: &str = "--review-workspace";
pub const RESTART_SYNCS: &str = "--restart-syncs";
pub const OAUTH_CLIENT: &str = "--oauth-client";
pub const OAUTH_CLIENTS: &str = "--oauth-clients";
pub const VAULT_RESEAL: &str = "--vault-reseal";
pub const CONNECT_TOKEN: &str = "--connect-token";
const USAGE: &str = "usage: server --adopt-workspace --into <slug> [--from <slug>] [--apply]\n\
                     \x20      server --agent-token <slug> <name>\n\
                     \x20      server --format-markdown <slug> [--apply]\n\
                     \x20      server --import linear <slug> [--from <file>] [--save <file>] [--apply]\n\
                     \x20      server --import github <slug> <owner/repo> --team <KEY> [...]\n\
                     \x20      server --erase-account <email> [--apply]\n\
                     \x20      server --disable-second-factor <email>\n\
                     \x20      server --erase-workspace <slug> [--apply] [--force]\n\
                     \x20      server --review-workspace\n\
                     \x20      server --restart-syncs\n\
                     \x20      server --vault-reseal\n\
                     \x20      server --connect-token <slug> <provider>   (token on standard input)\n\
                     \x20      server --oauth-client <name> <redirect address>...\n\
                     \x20      server --oauth-clients";

/// Run the operator command in `args`.
pub async fn run(st: &AppState, args: &[String]) -> anyhow::Result<()> {
    match args.first().map(String::as_str) {
        Some(AGENT) => {
            let [_, slug, name] = args else {
                anyhow::bail!(USAGE)
            };
            let (ws, token) = agent_token(st, slug, name).await?;
            println!("TRACKLET_TOKEN={token}\nTRACKLET_WORKSPACE={ws}");
        }
        Some(FORMAT) => {
            let (slug, apply) = match args {
                [_, slug] => (slug, false),
                [_, slug, flag] if flag == "--apply" => (slug, true),
                _ => anyhow::bail!(USAGE),
            };
            for line in format_markdown(st, slug, apply).await? {
                println!("{line}");
            }
        }
        Some(IMPORT) => {
            for line in import(st, &args[1..]).await? {
                println!("{line}");
            }
        }
        Some(ERASE) => {
            let (email, apply) = match args {
                [_, email] => (email, false),
                [_, email, flag] if flag == "--apply" => (email, true),
                _ => anyhow::bail!(USAGE),
            };
            for line in erase_account(st, email, apply).await? {
                println!("{line}");
            }
        }
        Some(SECOND_FACTOR_OFF) => {
            let [_, email] = args else {
                anyhow::bail!(USAGE)
            };
            if crate::second_factor::disable_for(st, email).await? {
                println!("two-step verification is now off for this account");
            } else {
                println!("this account had no two-step verification");
            }
        }
        Some(ERASE_WORKSPACE) => {
            let [_, slug, flags @ ..] = args else {
                anyhow::bail!(USAGE)
            };
            let (mut apply, mut force) = (false, false);
            for flag in flags {
                match flag.as_str() {
                    "--apply" => apply = true,
                    "--force" => force = true,
                    other => anyhow::bail!("unknown argument `{other}`\n{USAGE}"),
                }
            }
            for line in erase_workspace(st, slug, apply, force).await? {
                println!("{line}");
            }
        }
        Some(OAUTH_CLIENT) => {
            let [_, name, redirects @ ..] = args else {
                anyhow::bail!(USAGE)
            };
            if redirects.is_empty() {
                anyhow::bail!(USAGE);
            }
            let (id, secret) = crate::oauth::clients::register_ours(st, name, redirects).await?;
            println!("OAUTH_CLIENT_ID={id}\nOAUTH_CLIENT_SECRET={secret}");
            eprintln!("The secret is shown once; only its hash is kept.");
        }
        Some(OAUTH_CLIENTS) => {
            for line in crate::oauth::clients::list_ours(st).await? {
                println!("{line}");
            }
        }
        Some(VAULT_RESEAL) => {
            let keys = st
                .cfg
                .vault_keys
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("set TOKEN_VAULT_KEYS_FILE first"))?;
            let done = crate::vault::reseal_all(&st.pg, keys).await?;
            let secrets = crate::second_factor::reseal_all(&st.pg, keys).await?;
            println!(
                "{secrets} two-step secrets sealed under key {}",
                keys.current()
            );
            println!(
                "{done} connections' tokens sealed under key {}",
                keys.current()
            );
        }
        Some(CONNECT_TOKEN) => {
            let [_, slug, provider] = args else {
                anyhow::bail!(USAGE)
            };
            let mut token = String::new();
            std::io::stdin().read_line(&mut token)?;
            let (connection, account) = connect_token(st, slug, provider, token.trim()).await?;
            println!("connected {provider} as {account}: connection {connection}");
        }
        Some(RESTART_SYNCS) => {
            let restarted = crate::integrations::outbox::restart_syncs(st).await?;
            println!("{restarted} connections will sync again from where the database says");
        }
        Some(REVIEW) => {
            let done = crate::review::provision(st)
                .await
                .map_err(|e| anyhow::anyhow!("{}", e.1))?;
            for line in done {
                println!("{line}");
            }
        }
        Some(ADOPT) => {
            let (mut into, mut from, mut apply) = (None, None, false);
            let mut rest = args[1..].iter();
            while let Some(a) = rest.next() {
                match a.as_str() {
                    "--into" => into = rest.next(),
                    "--from" => from = rest.next(),
                    "--apply" => apply = true,
                    other => anyhow::bail!("unknown argument `{other}`\n{USAGE}"),
                }
            }
            let into = into.ok_or_else(|| anyhow::anyhow!(USAGE))?;
            let url = std::env::var("SOURCE_DATABASE_URL")
                .map_err(|_| anyhow::anyhow!("set SOURCE_DATABASE_URL"))?;
            let source = sqlx::postgres::PgPoolOptions::new()
                .max_connections(2)
                .connect(&url)
                .await?;
            for line in adopt(st, &source, from.map(String::as_str), into, apply).await? {
                println!("{line}");
            }
        }
        _ => anyhow::bail!(USAGE),
    }
    // Let the bus client send what was published before the process ends.
    st.bus.flush().await;
    Ok(())
}

/// Erase the person signing in as `email`. Returns the lines of the report.
pub async fn erase_account(st: &AppState, email: &str, apply: bool) -> anyhow::Result<Vec<String>> {
    let email = email.trim().to_lowercase();
    let account = sqlx::query_scalar!(
        "SELECT id FROM accounts WHERE email = $1 AND kind = 0",
        email
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| anyhow::anyhow!("no account for that address"))?;
    let plan = crate::erase::plan(st, account).await?;
    let mut report: Vec<String> = plan
        .spaces
        .iter()
        .map(|s| {
            let owner = if s.only_owner {
                ", and they are its only owner"
            } else {
                ""
            };
            format!(
                "{}: {} rows of their own to delete{owner}",
                s.slug, s.personal
            )
        })
        .collect();
    report.push(format!(
        "The account, its sessions, keys and phones go. What they wrote stays, as \"{}\".",
        crate::erase::DELETED_NAME
    ));
    if apply {
        crate::erase::erase(st, &plan).await?;
        report.push("Erased.".into());
    } else {
        report.push("Nothing was changed. Run again with --apply.".into());
    }
    Ok(report)
}

/// Delete the workspace called `slug` and everything in it. Returns the lines of the report.
/// One with more than one person in it is refused without `force`.
pub async fn erase_workspace(
    st: &AppState,
    slug: &str,
    apply: bool,
    force: bool,
) -> anyhow::Result<Vec<String>> {
    let ws = crate::erase_workspace::find(st, slug).await?;
    let plan = crate::erase_workspace::plan(st, ws).await?;
    let mut report = plan.lines();
    if plan.people > 1 && !force {
        anyhow::bail!(
            "{}\n{slug} has {} people in it: run again with --force to delete it anyway",
            report.join("\n"),
            plan.people
        );
    }
    if apply {
        crate::erase_workspace::erase(st, ws).await?;
        report.push("Deleted. Backups keep it until they are pruned.".into());
    } else {
        report.push("Nothing was changed. Run again with --apply.".into());
    }
    Ok(report)
}

async fn workspace(pool: &PgPool, slug: &str) -> anyhow::Result<Uuid> {
    sqlx::query_scalar!(
        "SELECT workspace_id FROM workspaces_index WHERE slug = $1",
        slug
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| anyhow::anyhow!("no workspace {slug}"))
}

/// Returns the lines of the report.
pub async fn adopt(
    st: &AppState,
    source: &PgPool,
    from: Option<&str>,
    into: &str,
    apply: bool,
) -> anyhow::Result<Vec<String>> {
    let ws = workspace(&st.pg, into).await?;
    let src = match from {
        Some(slug) => workspace(source, slug).await?,
        None => {
            let all = sqlx::query_scalar!("SELECT workspace_id FROM workspaces_index")
                .fetch_all(source)
                .await?;
            let [one] = all[..] else {
                anyhow::bail!(
                    "the source has {} workspaces: name one with --from",
                    all.len()
                );
            };
            one
        }
    };
    let members = sqlx::query!(
        "SELECT a.id, a.email, a.name, a.kind FROM accounts a
         JOIN workspace_members m ON m.account_id = a.id WHERE m.workspace_id = $1",
        src
    )
    .fetch_all(source)
    .await?;
    let mut report = Vec::new();
    let mut accounts = HashMap::new();
    for m in members {
        let known = sqlx::query_scalar!("SELECT id FROM accounts WHERE email = $1", m.email)
            .fetch_optional(&st.pg)
            .await?;
        let id = known.unwrap_or(m.id);
        let state = if known.is_some() { "known" } else { "new" };
        report.push(format!("account {} ({state})", m.name));
        accounts.insert(m.id, id);
        if apply {
            sqlx::query!(
                "INSERT INTO accounts (id, email, name, kind) VALUES ($1,$2,$3,$4)
                 ON CONFLICT (id) DO NOTHING",
                id,
                m.email,
                m.name,
                m.kind
            )
            .execute(&st.pg)
            .await?;
            sqlx::query!(
                "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2)
                 ON CONFLICT DO NOTHING",
                ws,
                id
            )
            .execute(&st.pg)
            .await?;
        }
    }
    let mut read = PgStore::new(source.clone()).begin(src).await?;
    let rows = read.all().await?;
    drop(read);
    let counters = sqlx::query!(
        "SELECT key, value FROM counters WHERE workspace_id = $1",
        src
    )
    .fetch_all(source)
    .await?
    .into_iter()
    .map(|c| (c.key, c.value))
    .collect();
    let adoption = Adoption {
        source: src,
        rows,
        accounts,
        counters,
    };
    let done = st.engine.adopt(ws, adoption, apply).await?;
    let verb = if apply { "added" } else { "to add" };
    for (model, n) in &done.added {
        report.push(format!("{n:>5} {model} {verb}"));
    }
    report.push(format!("{:>5} rows already there", done.kept));
    if apply && !done.added.is_empty() {
        // Nothing was logged: jumping ahead makes every client load the workspace afresh, and
        // older snapshots are dropped (the server writes new ones).
        sqlx::query!(
            "UPDATE workspace_sync_state SET last_sync_id = last_sync_id + 1000000,
             min_retained_sync_id = last_sync_id + 1000000 WHERE workspace_id = $1",
            ws
        )
        .execute(&st.pg)
        .await?;
        sqlx::query!("DELETE FROM snapshots WHERE workspace_id = $1", ws)
            .execute(&st.pg)
            .await?;
    }
    if !apply {
        report.push("Nothing was changed. Run again with --apply.".into());
    }
    Ok(report)
}

/// Format the issue descriptions and comments of workspace `slug` that are unformatted markdown.
/// Returns the lines of the report.
pub async fn format_markdown(
    st: &AppState,
    slug: &str,
    apply: bool,
) -> anyhow::Result<Vec<String>> {
    let ws = workspace(&st.pg, slug).await?;
    let mut read = st.store.begin(ws).await?;
    let rows = read.all().await?;
    drop(read);
    let owner = owner(st, ws).await?;
    let (mut descriptions, mut comments) = (0, 0);
    for row in rows {
        let field = match row.model {
            ModelKind::Issue => "description",
            ModelKind::Comment => "body",
            _ => continue,
        };
        let Some(Value::Bytes(stored)) = row.fields.get(field) else {
            continue;
        };
        let Some(formatted) = markdown::unformatted(&richtext::layout_of(stored)) else {
            continue;
        };
        match row.model {
            ModelKind::Issue => descriptions += 1,
            _ => comments += 1,
        }
        if !apply {
            continue;
        }
        let op = Op::LoroUpdate {
            model: row.model,
            id: row.id,
            field: field.into(),
            update: richtext::replace_with_layout(stored, &formatted),
        };
        // One transaction per text: one that cannot be written stops nothing else.
        match st
            .engine
            .mutate(&system_ctx(ws, owner), tx(vec![op]))
            .await?
        {
            protocol::ServerMsg::Ack { .. } => {}
            other => anyhow::bail!("could not format {}: {other:?}", row.id),
        }
    }
    let verb = if apply { "formatted" } else { "to format" };
    let mut report = vec![
        format!("{descriptions:>5} descriptions {verb}"),
        format!("{comments:>5} comments {verb}"),
    ];
    if !apply {
        report.push("Nothing was changed. Run again with --apply.".into());
    }
    Ok(report)
}

/// The first person of the workspace, whom operator changes are made as.
/// Connect workspace `slug` to `provider` with `token`, made by its first person, as an admin
/// would in the app (`integrations::connect_with_token`).
pub async fn connect_token(
    st: &AppState,
    slug: &str,
    provider: &str,
    token: &str,
) -> anyhow::Result<(Uuid, String)> {
    let ws = workspace(&st.pg, slug).await?;
    let by = owner(st, ws).await?;
    crate::integrations::connect_with_token(st, ws, provider, by, token)
        .await
        .map_err(|e| anyhow::anyhow!("{}", e.1))
}

async fn owner(st: &AppState, ws: Uuid) -> anyhow::Result<Uuid> {
    Ok(sqlx::query_scalar!(
        "SELECT a.id FROM accounts a JOIN workspace_members m ON m.account_id = a.id
         WHERE m.workspace_id = $1 AND a.kind = 0 ORDER BY a.id LIMIT 1",
        ws
    )
    .fetch_one(&st.pg)
    .await?)
}

/// The agent `name` of workspace `slug`, made if missing and a member of every team, with a new
/// token that can read, write and comment. Each bot gets its own name, so its own agent: the same
/// name gives another token of the same agent.
pub async fn agent_token(st: &AppState, slug: &str, name: &str) -> anyhow::Result<(Uuid, String)> {
    let name = crate::auth::agent_name(name).map_err(|e| anyhow::anyhow!(e.1))?;
    let ws = workspace(&st.pg, slug).await?;
    let owner = owner(st, ws).await?;
    let agent = sqlx::query_scalar!(
        "SELECT a.id FROM accounts a JOIN workspace_members m ON m.account_id = a.id
         WHERE m.workspace_id = $1 AND a.kind = 1 AND a.name = $2 ORDER BY a.id LIMIT 1",
        ws,
        name
    )
    .fetch_optional(&st.pg)
    .await?;
    let mut read = st.store.begin(ws).await?;
    let rows = read.all().await?;
    drop(read);
    let teams: Vec<Uuid> = rows
        .iter()
        .filter(|r| r.model == ModelKind::Team)
        .map(|r| r.id)
        .collect();
    let scopes = "read write comment";
    let Some(agent) = agent else {
        let (_, token) = add_agent(st, ws, owner, name, &teams, scopes)
            .await
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        return Ok((ws, token));
    };
    let missing: Vec<Op> = teams
        .iter()
        .filter(|team| {
            !rows.iter().any(|r| {
                r.model == ModelKind::Membership
                    && r.id_field("user_id") == Some(agent)
                    && r.id_field("team_id") == Some(**team)
            })
        })
        .map(|team| {
            let id = Uuid::new_v5(&NS, format!("{team}/member/{agent}").as_bytes());
            Op::Insert {
                model: ModelKind::Membership,
                id,
                fields: Membership {
                    id,
                    user_id: agent,
                    team_id: Some(*team),
                    role: ROLE_MEMBER,
                }
                .to_fields(),
            }
        })
        .collect();
    if !missing.is_empty() {
        match st
            .engine
            .mutate(&system_ctx(ws, owner), tx(missing))
            .await?
        {
            protocol::ServerMsg::Ack { .. } => {}
            other => anyhow::bail!("could not add the agent to the teams: {other:?}"),
        }
    }
    let token = issue_agent_token(st, ws, agent, name, scopes)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok((ws, token))
}

/// Read a source (or a saved file) and bring it into a workspace.
async fn import(st: &AppState, args: &[String]) -> anyhow::Result<Vec<String>> {
    use crate::import::{self, Bundle};
    let (mut words, mut from, mut save, mut team, mut apply) = (vec![], None, None, None, false);
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--from" => from = rest.next(),
            "--save" => save = rest.next(),
            "--team" => team = rest.next(),
            "--apply" => apply = true,
            flag if flag.starts_with("--") => anyhow::bail!("unknown argument `{flag}`\n{USAGE}"),
            word => words.push(word),
        }
    }
    let (source, slug, repository) = match words[..] {
        [source @ "linear", slug] => (source, slug, None),
        [source @ "github", slug, repository] => (source, slug, Some(repository)),
        _ => anyhow::bail!(USAGE),
    };
    let ws = workspace(&st.pg, slug).await?;
    let bundle: Bundle = match (from, repository) {
        (Some(file), _) => serde_json::from_slice(&std::fs::read(file)?)?,
        (None, None) => {
            let key = std::env::var("LINEAR_API_KEY")
                .map_err(|_| anyhow::anyhow!("set LINEAR_API_KEY"))?;
            import::linear::fetch(import::linear::API, &key).await?
        }
        (None, Some(repository)) => {
            let team = team.ok_or_else(|| anyhow::anyhow!("--team <KEY> is required"))?;
            let token = std::env::var("GITHUB_TOKEN").ok();
            let api = import::github::API;
            import::github::fetch(api, token.as_deref(), repository, team).await?
        }
    };
    if !bundle.source.starts_with(source) {
        anyhow::bail!("the file holds an import from `{}`", bundle.source);
    }
    if let Some(file) = save {
        std::fs::write(file, serde_json::to_vec_pretty(&bundle)?)?;
    }
    let mut read = st.store.begin(ws).await?;
    let owner = read
        .all()
        .await?
        .iter()
        .find(|r| r.model == ModelKind::Membership && is_owner(r.int("role")))
        .and_then(|r| r.id_field("user_id"))
        .ok_or_else(|| anyhow::anyhow!("the workspace has no owner"))?;
    drop(read);
    import::apply(st, ws, owner, &bundle, apply).await
}
