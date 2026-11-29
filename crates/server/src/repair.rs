//! `server --repair-integrity`: find, and with `--apply` fix, rows that break the team rules
//! (written before the server enforced them; `sync_server/src/engine/repair.rs` has the rules).
//! Owns: `Options`, `run`, the printed report. Entry point: called by `main` instead of serving.
//! Not allowed: serving requests or migrating the database; row contents are never printed.
use crate::state::AppState;
use sync_server::{RepairReport, Store};
use uuid::Uuid;

pub const FLAG: &str = "--repair-integrity";
const USAGE: &str = "usage: server --repair-integrity [--apply] [--workspace <id>]";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Write the fixes; without it nothing changes.
    pub apply: bool,
    /// Only this workspace; every workspace otherwise.
    pub workspace: Option<Uuid>,
}

impl Options {
    /// Parse the whole command line (without the program name). Anything unknown is an error, so
    /// a typo never turns a dry run into something else.
    pub fn parse(args: &[String]) -> anyhow::Result<Options> {
        let mut o = Options::default();
        let mut args = args.iter();
        while let Some(a) = args.next() {
            match a.as_str() {
                FLAG => {}
                "--apply" => o.apply = true,
                "--workspace" => {
                    let id = args.next().ok_or_else(|| anyhow::anyhow!(USAGE))?;
                    o.workspace = Some(id.parse()?);
                }
                other => anyhow::bail!("unknown argument `{other}`\n{USAGE}"),
            }
        }
        Ok(o)
    }
}

fn lines(ws: Uuid, r: &RepairReport, apply: bool) -> Vec<String> {
    let verb = if apply { "repaired" } else { "to repair" };
    let mut out = vec![format!(
        "workspace {ws}: {} {verb}, {} left as they are",
        r.findings.len(),
        r.unfixable.len()
    )];
    for f in &r.findings {
        let (model, id) = (f.model.name(), f.id);
        out.push(format!("  {model} {id}: {} -> {}", f.problem, f.fix));
    }
    for f in &r.unfixable {
        let (model, id) = (f.model.name(), f.id);
        out.push(format!("  {model} {id}: {} (not repaired)", f.problem));
    }
    out
}

/// Check (and with `apply`, repair) the chosen workspaces, printing what was found.
pub async fn run(st: &AppState, o: Options) -> anyhow::Result<()> {
    let known = st.store.list_workspaces().await?;
    let chosen = match o.workspace {
        Some(w) if !known.contains(&w) => anyhow::bail!("no workspace {w}"),
        Some(w) => vec![w],
        None => known,
    };
    let mut found = 0;
    for ws in chosen {
        let report = st.engine.repair_integrity(ws, o.apply).await?;
        found += report.findings.len();
        for line in lines(ws, &report, o.apply) {
            println!("{line}");
        }
    }
    if !o.apply && found > 0 {
        println!(
            "Nothing was changed. Back up the database, then run again with --apply to repair."
        );
    }
    // Let the bus client send what was published before the process ends.
    st.bus.flush().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &[&str]) -> anyhow::Result<Options> {
        Options::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn dry_run_unless_apply_is_spelled_out() {
        assert_eq!(parse(&[FLAG]).unwrap(), Options::default());
        let id = Uuid::from_u128(7);
        let o = parse(&[FLAG, "--apply", "--workspace", &id.to_string()]).unwrap();
        assert_eq!((o.apply, o.workspace), (true, Some(id)));
        assert!(parse(&[FLAG, "--aply"]).is_err());
        assert!(parse(&[FLAG, "--workspace"]).is_err());
        assert!(parse(&[FLAG, "--migrate-only"]).is_err());
    }
}
