//! Who may spend this server's money: AI credit (agent runs call the model with the operator's
//! API key) and storage for uploads. A provider writes one entitlement row per account with the
//! plan, and credit it was paid for; requests only read and count. With `BILLING` unset (the
//! default, and what a server for its own people wants) nothing is limited here.
//!
//! Providers: `mock` counts the accounts named in `BILLING_MOCK_ACCOUNTS` as having the plan;
//! `stripe` (`billing_stripe`) takes test keys only.
//!
//! Owns: `BillingConfig`, `Quotas`, `reconcile`, `account_made`, `agent_runs`, `wallet`,
//! `cost_credits`, `mine` and `GET /me/billing` (`mine`),
//! `spend`, `storage`, `keep_file`, `forget_file`, `erase_unlisted` (`files`), `NOT_ENTITLED`,
//! `STORAGE_FULL`, `workspace_pays`. Tables:
//! `billing_entitlements`, `ai_wallets`, `storage_files`. Entry points: the server's start,
//! `auth::account_for_email`, `ai::runs`, `attachments`, `web::billing`.
//! Not allowed: calling a payment provider (`billing_stripe` does); logging an address.
use crate::billing_stripe::StripeConfig;
use crate::state::AppState;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

mod files;
mod mine;

pub use files::erase_unlisted;
pub use mine::{Mine, mine, routes};

/// What a person without AI credit is told. No price and no way to pay is named: the phone apps
/// show this text, and their stores do not let it point to another payment.
pub const NOT_ENTITLED: &str = "your account has no AI credits left";
/// What a person whose storage is used up is told.
pub const STORAGE_FULL: &str = "your storage is full";
/// One credit: a US cent of model cost.
pub const MICRO_PER_CREDIT: i64 = 10_000;
/// What a model call cost, as people are told it: a started credit is a whole one.
pub fn cost_credits(micro: i64) -> i64 {
    let micro = micro.max(0);
    micro / MICRO_PER_CREDIT + i64::from(micro % MICRO_PER_CREDIT > 0)
}
/// The provider that takes the server's settings for a payment provider's word.
const MOCK: &str = "mock";
/// The plan the mock provider gives.
const PLAN: &str = "agents";
const MB: i64 = 1024 * 1024;

/// What the plan and its absence give. The defaults are today's offer; the operator can set others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quotas {
    /// AI credits each month without and with the plan.
    pub free_credits: i64,
    pub plan_credits: i64,
    /// AI credits in one bought pack.
    pub pack_credits: i64,
    /// Storage without and with the plan.
    pub free_storage_mb: i64,
    pub plan_storage_mb: i64,
    /// What the plan and one pack cost, in euro cents: a payment of less gives nothing.
    pub plan_price_cents: i64,
    pub pack_price_cents: i64,
}

impl Default for Quotas {
    fn default() -> Self {
        Quotas {
            free_credits: 0,
            plan_credits: 400,
            pack_credits: 500,
            free_storage_mb: 1_024,
            plan_storage_mb: 20_480,
            plan_price_cents: 900,
            pack_price_cents: 900,
        }
    }
}

impl Quotas {
    /// `BILLING_FREE_AI_CREDITS` and the others. An unreadable number is an error: a server told
    /// to bound spending does not start with another bound than the one written.
    pub fn from_vars(var: &impl Fn(&str) -> Option<String>) -> Result<Quotas, &'static str> {
        let mut q = Quotas::default();
        for (name, value) in [
            ("BILLING_FREE_AI_CREDITS", &mut q.free_credits),
            ("BILLING_PLAN_AI_CREDITS", &mut q.plan_credits),
            ("BILLING_PACK_AI_CREDITS", &mut q.pack_credits),
            ("BILLING_FREE_STORAGE_MB", &mut q.free_storage_mb),
            ("BILLING_PLAN_STORAGE_MB", &mut q.plan_storage_mb),
            ("BILLING_PLAN_PRICE_CENTS", &mut q.plan_price_cents),
            ("BILLING_PACK_PRICE_CENTS", &mut q.pack_price_cents),
        ] {
            if let Some(set) = var(name) {
                *value = set
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n| (0..=1_000_000_000).contains(n))
                    .ok_or("a BILLING_ quota is not a number from 0 to 1000000000")?;
            }
        }
        Ok(q)
    }
}

/// `BILLING` and `BILLING_MOCK_ACCOUNTS`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BillingConfig {
    /// Nothing is sold and nothing is limited by a plan.
    #[default]
    Off,
    /// The accounts of these addresses (lower case) have the plan.
    Mock { accounts: Vec<String> },
    /// Stripe, with test keys.
    Stripe(StripeConfig),
    /// What was set cannot be understood: the server does not start (`Config::validate`), and
    /// nobody has the plan.
    Invalid(&'static str),
}

impl BillingConfig {
    /// From every `BILLING` setting.
    pub fn from_vars(var: &impl Fn(&str) -> Option<String>) -> BillingConfig {
        let accounts = var("BILLING_MOCK_ACCOUNTS");
        match var("BILLING").as_deref().map(str::trim) {
            Some("stripe") if accounts.is_none() => StripeConfig::from_vars(var)
                .map_or_else(BillingConfig::Invalid, BillingConfig::Stripe),
            Some("stripe") => BillingConfig::Invalid("BILLING_MOCK_ACCOUNTS is for BILLING=mock"),
            _ => BillingConfig::read(var("BILLING"), accounts),
        }
    }

    /// Whose word counts, when anything is limited.
    pub fn provider(&self) -> Option<&'static str> {
        match self {
            BillingConfig::Mock { .. } => Some(MOCK),
            BillingConfig::Stripe(_) => Some(crate::billing_stripe::PROVIDER),
            BillingConfig::Off | BillingConfig::Invalid(_) => None,
        }
    }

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
            Some(_) => BillingConfig::Invalid("BILLING can be `mock`, `stripe` or `off`"),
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

/// Whether `account` may start agent runs: it has AI credit left, or nothing is limited.
pub async fn agent_runs(st: &AppState, account: Uuid) -> sqlx::Result<bool> {
    Ok(match st.cfg.billing {
        BillingConfig::Off => true,
        BillingConfig::Invalid(_) => false,
        BillingConfig::Mock { .. } | BillingConfig::Stripe(_) => {
            wallet(st, account).await?.left_micro() > 0
        }
    })
}

/// An account's AI credit in its current period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wallet {
    pub plan: bool,
    /// The monthly allowance, and how much of it is used.
    pub monthly_micro: i64,
    pub used_micro: i64,
    pub bought_micro: i64,
}

impl Wallet {
    /// What may still be spent.
    pub fn left_micro(&self) -> i64 {
        (self.monthly_micro - self.used_micro)
            .max(0)
            .saturating_add(self.bought_micro)
    }
}

/// Where an account's plan comes from. Both may be so: its own counts first.
#[derive(Clone, Copy, Default, sqlx::FromRow)]
struct PlanOf {
    own: bool,
    /// The workspace whose seat gives it.
    seat: Option<Uuid>,
}

impl PlanOf {
    fn any(self) -> bool {
        self.own || self.seat.is_some()
    }

    /// The workspace whose shared allowance this account draws on.
    fn team(self) -> Option<Uuid> {
        self.seat.filter(|_| !self.own)
    }
}

/// Takes the caller's connection where it holds one: asking the pool for a second while a lock is
/// held would stall everyone when the pool runs out.
async fn plan_of<'c>(
    st: &AppState,
    db: impl PgExecutor<'c>,
    account: Uuid,
) -> sqlx::Result<PlanOf> {
    let Some(provider) = st.cfg.billing.provider() else {
        return Ok(PlanOf::default());
    };
    sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM billing_entitlements
                 WHERE account_id = $1 AND provider = $2 AND agent_runs) AS own,
             CASE WHEN $2 = 'stripe' THEN billing_team_of($1) END AS seat",
    )
    .bind(account)
    .bind(provider)
    .fetch_one(db)
    .await
}

/// Whether somebody pays for `ws`: its team plan runs, or a member has the plan. Where nothing
/// is sold (`BILLING` off), nobody does.
pub async fn workspace_pays(st: &AppState, ws: Uuid) -> sqlx::Result<bool> {
    let Some(provider) = st.cfg.billing.provider() else {
        return Ok(false);
    };
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM billing_teams
                 WHERE workspace_id = $1 AND $2 = 'stripe' AND running
                   AND period_sub = subscription_id)
             OR EXISTS(SELECT 1 FROM workspace_members m
                 JOIN billing_entitlements e ON e.account_id = m.account_id
                 WHERE m.workspace_id = $1 AND e.provider = $2 AND e.agent_runs
                   AND holds_role($1, e.account_id))",
    )
    .bind(ws)
    .bind(provider)
    .fetch_one(&st.pg)
    .await
}

/// The workspace whose seat gives `account` the plan now, if any.
pub async fn seat_workspace(st: &AppState, account: Uuid) -> sqlx::Result<Option<Uuid>> {
    Ok(plan_of(st, &st.pg, account).await?.seat)
}

fn monthly_micro(st: &AppState, plan: bool) -> i64 {
    let q = st.cfg.quotas;
    let credits = if plan { q.plan_credits } else { q.free_credits };
    credits.saturating_mul(MICRO_PER_CREDIT)
}

pub async fn wallet(st: &AppState, account: Uuid) -> sqlx::Result<Wallet> {
    let of = plan_of(st, &st.pg, account).await?;
    let plan = of.any();
    let (used_micro, bought_micro): (i64, i64) = sqlx::query_as(
        "SELECT CASE WHEN period = billing_period($1, $2) THEN used_micro ELSE 0 END, bought_micro
         FROM ai_wallets WHERE account_id = $1",
    )
    .bind(account)
    .bind(plan)
    .fetch_optional(&st.pg)
    .await?
    .unwrap_or_default();
    let monthly = monthly_micro(st, plan);
    // Seated members cannot use more together than their workspace paid for.
    let used_micro = match of.team() {
        Some(ws) => used_micro.max(monthly.saturating_sub(pool_left(&st.pg, ws, false).await?)),
        None => used_micro,
    };
    Ok(Wallet {
        plan,
        monthly_micro: monthly,
        used_micro,
        bought_micro,
    })
}

/// Count what a turn of `account`'s run cost: from the period's allowance first, the rest from
/// bought credit. Part of the transaction that keeps the turn.
pub async fn spend(
    st: &AppState,
    tx: &mut PgConnection,
    account: Uuid,
    micro: i64,
) -> sqlx::Result<()> {
    if st.cfg.billing.provider().is_none() {
        return Ok(());
    }
    let of = plan_of(st, &mut *tx, account).await?;
    let plan = of.any();
    let monthly = monthly_micro(st, plan);
    sqlx::query(
        "INSERT INTO ai_wallets (account_id, period)
         VALUES ($1, billing_period($1, $2)) ON CONFLICT (account_id) DO NOTHING",
    )
    .bind(account)
    .bind(plan)
    .execute(&mut *tx)
    .await?;
    let (used, bought): (i64, i64) = sqlx::query_as(
        "SELECT CASE WHEN period = billing_period($1, $2) THEN used_micro ELSE 0 END, bought_micro
         FROM ai_wallets WHERE account_id = $1 FOR UPDATE",
    )
    .bind(account)
    .bind(plan)
    .fetch_one(&mut *tx)
    .await?;
    let mut left = (monthly - used).max(0);
    if let Some(ws) = of.team() {
        left = left.min(pool_left(&mut *tx, ws, true).await?);
    }
    let allowed = micro.clamp(0, left);
    if let Some(ws) = of.team() {
        sqlx::query(
            "UPDATE billing_teams SET spent_micro = spent_micro + $2 WHERE workspace_id = $1",
        )
        .bind(ws)
        .bind(allowed)
        .execute(&mut *tx)
        .await?;
    }
    // A turn paid with bought credit alone leaves what another period used as it was.
    sqlx::query(
        "UPDATE ai_wallets SET bought_micro = $3,
             period = CASE WHEN $4 THEN billing_period($1, $5) ELSE period END,
             used_micro = CASE WHEN $4 THEN $2 ELSE used_micro END
         WHERE account_id = $1",
    )
    .bind(account)
    .bind(used.saturating_add(allowed))
    .bind(bought.saturating_sub(micro.max(0) - allowed))
    .bind(allowed > 0)
    .bind(plan)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// What is left of the allowance a workspace's seats share, locked when it is to be spent.
async fn pool_left<'c>(db: impl PgExecutor<'c>, ws: Uuid, lock: bool) -> sqlx::Result<i64> {
    let sql = if lock {
        "SELECT greatest(pool_micro - spent_micro, 0) FROM billing_teams
         WHERE workspace_id = $1 FOR UPDATE"
    } else {
        "SELECT greatest(pool_micro - spent_micro, 0) FROM billing_teams WHERE workspace_id = $1"
    };
    sqlx::query_scalar(sql).bind(ws).fetch_one(db).await
}

async fn used_bytes<'c>(db: impl PgExecutor<'c>, account: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT coalesce(sum(size), 0)::bigint FROM storage_files
         WHERE account_id = $1 AND unlisted_at IS NULL",
    )
    .bind(account)
    .fetch_one(db)
    .await
}

fn storage_limit(st: &AppState, plan: bool) -> Option<i64> {
    st.cfg.billing.provider()?;
    let q = st.cfg.quotas;
    let mb = if plan {
        q.plan_storage_mb
    } else {
        q.free_storage_mb
    };
    Some(mb.saturating_mul(MB))
}

/// What `account` has stored, and how much it may. `None`: no limit here.
pub async fn storage(st: &AppState, account: Uuid) -> sqlx::Result<(i64, Option<i64>)> {
    let used = used_bytes(&st.pg, account).await?;
    let plan = plan_of(st, &st.pg, account).await?.any();
    Ok((used, storage_limit(st, plan)))
}

/// Count a file `account` is about to store, unless it would not fit. `Some(true)`: counted now;
/// `Some(false)`: the key was counted before; `None`: no room. Counted with billing off too, so
/// that turning it on knows what is stored.
pub async fn keep_file(
    st: &AppState,
    ws: Uuid,
    account: Uuid,
    key: &str,
    size: i64,
) -> sqlx::Result<Option<bool>> {
    let mut tx = st.pg.begin().await?;
    // Uploads of one account are counted one by one.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('storage ' || $1::text, 0))")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM storage_files WHERE s3_key = $1)")
            .bind(key)
            .fetch_one(&mut *tx)
            .await?;
    if known {
        return Ok(Some(false));
    }
    let used = used_bytes(&mut *tx, account).await?;
    let limit = storage_limit(st, plan_of(st, &mut *tx, account).await?.any());
    if let Some(limit) = limit
        && (used.saturating_add(size) > limit
            || !files::room_to_hold(&mut tx, account, size, limit).await?)
    {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO storage_files (s3_key, workspace_id, account_id, size)
         VALUES ($1, $2, $3, $4) ON CONFLICT (s3_key) DO NOTHING",
    )
    .bind(key)
    .bind(ws)
    .bind(account)
    .bind(size)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(true))
}

/// A counted file was not stored after all.
pub async fn forget_file(st: &AppState, key: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM storage_files WHERE s3_key = $1")
        .bind(key)
        .execute(&st.pg)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(provider: &str, accounts: &str) -> BillingConfig {
        let some = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
        BillingConfig::read(some(provider), some(accounts))
    }

    #[test]
    fn a_started_credit_is_a_whole_one() {
        for (micro, credits) in [(-1, 0), (0, 0), (1, 1), (10_000, 1), (10_001, 2)] {
            assert_eq!(cost_credits(micro), credits, "{micro}");
        }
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
