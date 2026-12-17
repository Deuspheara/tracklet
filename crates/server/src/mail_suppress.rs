//! Addresses that bounced or complained: no notification mail goes to them any more. Said by the
//! operator for now (`--mail-suppress`, `--mail-unsuppress`, `--mail-suppressed`); a mail
//! provider's report can write here too once the provider is known. Sign-in and erase codes are
//! never held back.
//!
//! Owns: `suppress`, `release`, `is_suppressed`, `list`, `run`. Table: `mail_suppressed`.
use crate::state::AppState;
use sqlx::PgPool;

pub const SUPPRESS: &str = "--mail-suppress";
pub const UNSUPPRESS: &str = "--mail-unsuppress";
pub const LIST: &str = "--mail-suppressed";
pub const FLAGS: [&str; 3] = [SUPPRESS, UNSUPPRESS, LIST];
const USAGE: &str = "usage: server --mail-suppress <address> bounce|complaint\n\
                     \x20      server --mail-unsuppress <address>\n\
                     \x20      server --mail-suppressed";

/// Stop mailing `address`; says again why when it is already there.
pub async fn suppress(pg: &PgPool, address: &str, reason: &str) -> anyhow::Result<()> {
    anyhow::ensure!(["bounce", "complaint"].contains(&reason), USAGE);
    sqlx::query(
        "INSERT INTO mail_suppressed (address, reason) VALUES ($1, $2) \
         ON CONFLICT (address) DO UPDATE SET reason = $2",
    )
    .bind(address.trim().to_lowercase())
    .bind(reason)
    .execute(pg)
    .await?;
    Ok(())
}

/// Mail `address` again. Whether it was there.
pub async fn release(pg: &PgPool, address: &str) -> sqlx::Result<bool> {
    let done = sqlx::query("DELETE FROM mail_suppressed WHERE address = $1")
        .bind(address.trim().to_lowercase())
        .execute(pg)
        .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn is_suppressed(pg: &PgPool, address: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mail_suppressed WHERE address = $1)")
        .bind(address.trim().to_lowercase())
        .fetch_one(pg)
        .await
}

/// One line for each address: `address<TAB>reason<TAB>since (UTC)`.
pub async fn list(pg: &PgPool) -> sqlx::Result<Vec<String>> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT address, reason, since::date::text FROM mail_suppressed ORDER BY since, address",
    )
    .fetch_all(pg)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(a, r, s)| format!("{a}\t{r}\t{s}"))
        .collect())
}

/// Run the operator command in `args`.
pub async fn run(st: &AppState, args: &[String]) -> anyhow::Result<()> {
    match args {
        [flag, address, reason] if flag == SUPPRESS => {
            suppress(&st.pg, address, reason).await?;
            println!("No more mail to {address}.");
        }
        [flag, address] if flag == UNSUPPRESS => {
            let was = release(&st.pg, address).await?;
            println!(
                "{}",
                if was {
                    "Mailed again."
                } else {
                    "It was not set aside."
                }
            );
        }
        [flag] if flag == LIST => {
            for line in list(&st.pg).await? {
                println!("{line}");
            }
        }
        _ => anyhow::bail!(USAGE),
    }
    Ok(())
}
