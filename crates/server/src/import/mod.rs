//! Importing from another tracker. A source is read into a neutral `Bundle` (`linear`,
//! `github`, `jira`, or a saved file), which is then written into a workspace through the normal write
//! pipeline. Every row's id comes from the source's own ids, so running an import again only
//! adds what is new and never changes what is already there.
//!
//! People are matched to members by email; the others become members without an account
//! (they cannot sign in), so that issues and comments keep their authors.
//! Owns: `Bundle`, `plan`, `apply`. Entry points: `server --import` (`operator`), and `runs` for
//! Jira imports started from the apps (`jira`, ADR 0031).
mod bundle;
pub mod github;
pub mod jira;
pub mod linear;
mod plan;
pub mod runs;

pub use bundle::*;
pub use plan::{Plan, plan};

use crate::state::AppState;
use protocol::ServerMsg;
use sync_server::Store;
use sync_server::{testkit::system_ctx, transaction as tx};
use uuid::Uuid;

/// Write `bundle` into workspace `ws` (or only say what would be written), on behalf of
/// `importer`. Returns the report's lines.
pub async fn apply(
    st: &AppState,
    ws: Uuid,
    importer: Uuid,
    bundle: &Bundle,
    write: bool,
) -> anyhow::Result<Vec<String>> {
    let mut read = st.store.begin(ws).await?;
    let rows = read.all().await?;
    drop(read);
    let planned = plan(&rows, importer, bundle);
    let mut report = planned.report();
    if !write {
        report.push("Nothing was written. Add --apply to import.".into());
        return Ok(report);
    }
    // Marked before they are written, so that no run can read one unmarked.
    for &row in &planned.outside {
        crate::outside::mark(st, ws, row).await?;
    }
    let mut refused = 0;
    for step in &planned.steps {
        let ctx = system_ctx(ws, step.actor);
        match st.engine.mutate(&ctx, tx(step.ops.clone())).await? {
            ServerMsg::Ack { .. } => {}
            other => {
                refused += 1;
                if refused <= 10 {
                    report.push(format!("refused: {} ({other:?})", step.what));
                }
            }
        }
    }
    report.push(match refused {
        0 => "Imported.".into(),
        n => format!("Imported, except {n} changes the server refused."),
    });
    Ok(report)
}
