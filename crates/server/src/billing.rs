//! Who may spend this server's money: today, who may start agent runs, which call the model with
//! the operator's API key. A provider writes one entitlement row per paying account and requests
//! only read that row, so a real payment provider can replace the mock without touching what
//! enforces it. With `BILLING` unset (a server for its own people) nothing is limited here.
//!
//! There is no payment provider yet: `BILLING=mock` counts the accounts named in
//! `BILLING_MOCK_ACCOUNTS` as paying, and nobody else.
//!
//! Owns: `BillingConfig`, `reconcile`, `account_made`, `agent_runs`, `NOT_ENTITLED`. Table:
//! `billing_entitlements`. Entry points: the server's start, `auth::account_for_email`,
//! `ai::runs`.
//! Not allowed: calling a payment provider from a request; logging an address.
use crate::state::AppState;
use uuid::Uuid;

/// What a person without the plan is told.
pub const NOT_ENTITLED: &str = "your account has no plan that includes agent runs";
/// The provider that takes the server's settings for a payment provider's word.
const MOCK: &str = "mock";
/// The plan the mock provider gives.
const PLAN: &str = "agents";

/// `BILLING` and `BILLING_MOCK_ACCOUNTS`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BillingConfig {
    /// Nothing is sold and nothing is limited by a plan.
    #[default]
    Off,
    /// The accounts of these addresses (lower case) have the plan.
    Mock { accounts: Vec<String> },
    /// What was set cannot be understood: the server does not start (`Config::validate`), and
    /// nobody has the plan.
    Invalid(&'static str),
}

impl BillingConfig {
    /// From the two settings as written. A server told to bound spending must not start without
    /// the bound because of a typing mistake.
    pub fn read(provider: Option<String>, accounts: Option<String>) -> BillingConfig {
        let accounts: Vec<String> = accounts
            .unwrap_or_default()
            .split([',', ';', ' '])
            .map(|a| a.trim().to_lowercase())
            .filter(|a| !a.is_empty())
            .collect();
        match provider.as_deref().map(str::trim) {
            Some(MOCK) if accounts.iter().all(|a| a.contains('@')) => {
                BillingConfig::Mock { accounts }
            }
            Some(MOCK) => {
                BillingConfig::Invalid("BILLING_MOCK_ACCOUNTS holds something that is no address")
            }
            None | Some("" | "off") if accounts.is_empty() => BillingConfig::Off,
            None | Some("" | "off") => BillingConfig::Invalid(
                "BILLING_MOCK_ACCOUNTS is set: set BILLING=mock too, or remove it",
            ),
            Some(_) => BillingConfig::Invalid("BILLING can be `mock` or `off`"),
        }
    }
}

/// Make the rows say what the provider says now. Called when the server starts: an account taken
/// off the list loses the plan then.
pub async fn reconcile(st: &AppState) -> sqlx::Result<()> {
    let BillingConfig::Mock { accounts } = &st.cfg.billing else {
        if st.cfg.billing == BillingConfig::Off && st.cfg.model.is_some() {
            tracing::warn!("BILLING is off: every member can start agent runs on this key");
        }
        return Ok(());
    };
    let mut tx = st.pg.begin().await?;
    sqlx::query(
        "DELETE FROM billing_entitlements WHERE provider = $1 AND account_id NOT IN
             (SELECT id FROM accounts WHERE lower(email) = ANY($2) AND kind = 0)",
    )
    .bind(MOCK)
    .bind(accounts)
    .execute(&mut *tx)
    .await?;
    let entitled = sqlx::query(
        "INSERT INTO billing_entitlements (account_id, provider, plan, agent_runs)
         SELECT id, $1, $2, true FROM accounts WHERE lower(email) = ANY($3) AND kind = 0
         ON CONFLICT (account_id) DO UPDATE
             SET provider = $1, plan = $2, agent_runs = true, updated_at = now()",
    )
    .bind(MOCK)
    .bind(PLAN)
    .bind(accounts)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    tracing::info!(
        listed = accounts.len(),
        entitled,
        "billing: the mock provider"
    );
    Ok(())
}

/// A person's account was just made: give it what the provider says it has.
pub async fn account_made(st: &AppState, account: Uuid, email: &str) -> sqlx::Result<()> {
    let BillingConfig::Mock { accounts } = &st.cfg.billing else {
        return Ok(());
    };
    if !accounts.iter().any(|a| a == email) {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO billing_entitlements (account_id, provider, plan, agent_runs)
         VALUES ($1, $2, $3, true) ON CONFLICT (account_id) DO NOTHING",
    )
    .bind(account)
    .bind(MOCK)
    .bind(PLAN)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Whether `account` may start agent runs.
pub async fn agent_runs(st: &AppState, account: Uuid) -> sqlx::Result<bool> {
    match st.cfg.billing {
        BillingConfig::Off => Ok(true),
        BillingConfig::Invalid(_) => Ok(false),
        BillingConfig::Mock { .. } => {
            sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM billing_entitlements
                     WHERE account_id = $1 AND provider = $2 AND agent_runs)",
            )
            .bind(account)
            .bind(MOCK)
            .fetch_one(&st.pg)
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(provider: &str, accounts: &str) -> BillingConfig {
        let some = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
        BillingConfig::read(some(provider), some(accounts))
    }

    #[test]
    fn billing_is_off_unless_asked_and_a_mistake_stops_the_server() {
        assert_eq!(read("", ""), BillingConfig::Off);
        assert_eq!(read("off", ""), BillingConfig::Off);
        assert_eq!(
            read("mock", " Owner@Example.test, b@example.test"),
            BillingConfig::Mock {
                accounts: vec!["owner@example.test".into(), "b@example.test".into()]
            }
        );
        // Nobody listed: nobody has the plan.
        assert_eq!(read("mock", ""), BillingConfig::Mock { accounts: vec![] });
        for (provider, accounts) in [
            ("", "owner@example.test"),
            ("off", "owner@example.test"),
            ("Mock", ""),
            ("stripe", ""),
            ("mock", "owner"),
        ] {
            let got = read(provider, accounts);
            assert!(
                matches!(got, BillingConfig::Invalid(_)),
                "{provider} {accounts}"
            );
        }
    }
}
