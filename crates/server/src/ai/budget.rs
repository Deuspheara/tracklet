//! What a run has used, and which limit that reaches. Everything is read from the database, so
//! a run counts the same after a crash.
//!
//! Time is the wall clock from the run's first turn, less the time its approvals waited for a
//! person: someone deciding tomorrow costs a run nothing. Everything else counts, a pause the
//! model API asks for and a server that was stopped included.
//!
//! Owns: `Used`, `Stop`, `used`, `start_clock`.
//! Not allowed: ending a run (that is `runs`).
use super::limits::{Limit, Limits};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

/// What a run has used so far.
#[derive(Clone, Copy, Debug, Default)]
pub struct Used {
    pub turns: i64,
    pub tokens: i64,
    pub micro_usd: i64,
    /// Time worked, in milliseconds.
    pub working_ms: i64,
    /// Tokens of the workspace's runs of the last day.
    pub day_tokens: i64,
}

/// The limit a run reached, and the words for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub limit: Limit,
    pub words: String,
}

/// Ten millionths of a dollar are a thousandth of a cent.
const MICRO_USD_A_CENT: i64 = 10_000;

/// `n` with its thousands apart.
fn grouped(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Stop {
    pub fn new(limit: Limit, at: i64) -> Self {
        let many = grouped(at);
        let words = match limit {
            Limit::RunTurns => format!("the run reached its limit of {many} model turns"),
            Limit::RunTokens => format!("the run reached its limit of {many} tokens"),
            Limit::RunCost => format!(
                "the run reached its limit of {many} credit{}",
                if at == 1 { "" } else { "s" }
            ),
            Limit::RunMinutes => format!(
                "the run reached its time limit of {many} minutes (waiting for approval does \
                 not count)"
            ),
            Limit::DayTokens => {
                format!("the workspace reached its limit of {many} tokens in a day")
            }
            // No run is stopped by these: past them a person is asked.
            Limit::RunRows | Limit::HourRows | Limit::BatchRows => {
                format!("the run reached the limit {}", limit.key())
            }
        };
        Stop { limit, words }
    }
}

/// What is shown of why a run failed. A run stopped before limits were said in credits kept
/// words in money, which nobody is shown any more.
pub fn shown_problem(problem: Option<String>) -> Option<String> {
    let cents = problem
        .as_deref()
        .and_then(|p| p.strip_prefix("the run reached its money limit of $"))
        .and_then(|amount| amount.replace([',', '.'], "").parse().ok());
    // A credit is a cent of model cost, so the number is the same.
    cents.map_or(problem, |n| Some(Stop::new(Limit::RunCost, n).words))
}

impl Used {
    /// The time left before the run's time limit.
    pub fn time_left(&self, limits: &Limits) -> Duration {
        let allowed = limits.get(Limit::RunMinutes).saturating_mul(60_000);
        Duration::from_millis(u64::try_from(allowed - self.working_ms).unwrap_or(0))
    }

    /// Whether the run has worked as long as it may.
    pub fn out_of_time(&self, limits: &Limits) -> Option<Stop> {
        let minutes = limits.get(Limit::RunMinutes);
        self.time_left(limits)
            .is_zero()
            .then(|| Stop::new(Limit::RunMinutes, minutes))
    }

    /// The limit that lets the run ask the model no more, if one does.
    pub fn reached(&self, limits: &Limits) -> Option<Stop> {
        let over = |limit: Limit, used: i64, scale: i64| {
            let at = limits.get(limit);
            (used >= at.saturating_mul(scale)).then(|| Stop::new(limit, at))
        };
        over(Limit::RunTurns, self.turns, 1)
            .or_else(|| over(Limit::RunTokens, self.tokens, 1))
            .or_else(|| over(Limit::RunCost, self.micro_usd, MICRO_USD_A_CENT))
            .or_else(|| self.out_of_time(limits))
            .or_else(|| over(Limit::DayTokens, self.day_tokens, 1))
    }
}

/// The run's first turn starts its clock.
pub async fn start_clock(pg: &PgPool, run: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE ai_runs SET started_at = now() WHERE id = $1 AND started_at IS NULL",
        run
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// What `run` has used; nothing for a run that is not there.
pub async fn used(pg: &PgPool, run: Uuid) -> sqlx::Result<Used> {
    // An approval waits from when it was asked until it was decided, expired, or the run ended.
    let found = sqlx::query!(
        r#"SELECT r.turns, r.input_tokens + r.output_tokens AS "tokens!", r.cost_micro_usd,
                  coalesce((extract(epoch FROM
                      coalesce(r.finished_at, now()) - r.started_at) * 1000)::bigint, 0)
                      AS "elapsed!",
                  coalesce((SELECT (extract(epoch FROM sum(greatest(
                          least(coalesce(p.decided_at, r.finished_at, now()), p.expires_at)
                              - p.created_at, interval '0'))) * 1000)::bigint
                      FROM ai_approvals p JOIN ai_tool_calls c ON c.id = p.call_id
                      WHERE c.run_id = r.id), 0) AS "waited!",
                  (SELECT coalesce(sum(d.input_tokens + d.output_tokens), 0)::bigint
                      FROM ai_runs d WHERE d.workspace_id = r.workspace_id
                          AND d.created_at > now() - interval '1 day') AS "day!"
           FROM ai_runs r WHERE r.id = $1"#,
        run
    )
    .fetch_optional(pg)
    .await?;
    Ok(found.map_or_else(Used::default, |r| Used {
        turns: r.turns.into(),
        tokens: r.tokens,
        micro_usd: r.cost_micro_usd,
        working_ms: (r.elapsed - r.waited).max(0),
        day_tokens: r.day,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_limit_reached_is_named() {
        let limits = Limits::default();
        let mut used = Used {
            turns: 19,
            tokens: 399_999,
            micro_usd: 1_999_999,
            working_ms: 15 * 60_000 - 1,
            day_tokens: 1_999_999,
        };
        assert_eq!(used.reached(&limits), None);
        assert_eq!(used.time_left(&limits), Duration::from_millis(1));
        let stopped = |used: &Used| used.reached(&limits).unwrap().limit;
        used.day_tokens = 2_000_000;
        assert_eq!(stopped(&used), Limit::DayTokens);
        used.working_ms += 1;
        assert_eq!(stopped(&used), Limit::RunMinutes);
        used.micro_usd = 2_000_000;
        assert_eq!(stopped(&used), Limit::RunCost);
        used.tokens = 400_000;
        assert_eq!(stopped(&used), Limit::RunTokens);
        used.turns = 20;
        assert_eq!(stopped(&used), Limit::RunTurns);
    }

    #[test]
    fn words_kept_in_money_are_shown_in_credits() {
        let kept = |words: &str| shown_problem(Some(words.to_string()));
        assert_eq!(
            kept("the run reached its money limit of $1,002.05").as_deref(),
            Some("the run reached its limit of 100,205 credits")
        );
        for other in [
            "the model is away",
            "the run reached its limit of 2 credits",
        ] {
            assert_eq!(kept(other).as_deref(), Some(other));
        }
        assert_eq!(shown_problem(None), None);
    }

    #[test]
    fn a_stop_says_which_limit_and_how_much() {
        assert_eq!(
            Stop::new(Limit::RunCost, 205).words,
            "the run reached its limit of 205 credits"
        );
        assert_eq!(
            Stop::new(Limit::RunCost, 1).words,
            "the run reached its limit of 1 credit"
        );
        assert_eq!(
            Stop::new(Limit::RunTokens, 400_000).words,
            "the run reached its limit of 400,000 tokens"
        );
    }
}
