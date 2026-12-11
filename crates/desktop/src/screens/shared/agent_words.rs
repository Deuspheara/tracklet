//! How what agents ask, do and may use is said and typed: the same words as the web app
//! (`apps/web/src/features/settings/agents`). Used by the agent screen and the agent actions
//! page.
//!
//! Owns: `LimitKind`, `LIMITS`, `dollars`, `cost`, `typed`, `said`, `read`, `explain`,
//! `bounds`, `reason`, `sentence`, `status_word`, `run_word`, `usage`, `batch_offer`, `until`.
//! Pure functions.
//! Not allowed: gpui, state access.
use crate::i18n;
use crate::services::api_ai::{Approval, Limit, RunDetail, going};

/// How a limit is listed.
pub struct LimitKind {
    pub key: &'static str,
    /// Bounds a run (else: what an agent writes without asking).
    pub of_runs: bool,
    pub title: i18n::Msg,
    pub hint: i18n::Msg,
    /// Typed in dollars, kept in cents.
    pub money: bool,
}

const fn kind(key: &'static str, of_runs: bool, title: i18n::Msg, hint: i18n::Msg) -> LimitKind {
    LimitKind {
        key,
        of_runs,
        title,
        hint,
        money: false,
    }
}

/// In the order they are listed. A limit the server has and this list lacks is not shown.
pub const LIMITS: [LimitKind; 8] = [
    LimitKind {
        money: true,
        ..kind(
            "run_cost_cents",
            true,
            i18n::MAC_AGENT_RUN_MONEY,
            i18n::MAC_AGENT_RUN_MONEY_HINT,
        )
    },
    kind(
        "run_minutes",
        true,
        i18n::MAC_AGENT_RUN_MINUTES,
        i18n::MAC_AGENT_RUN_MINUTES_HINT,
    ),
    kind(
        "run_turns",
        true,
        i18n::MAC_AGENT_RUN_TURNS,
        i18n::MAC_AGENT_RUN_TURNS_HINT,
    ),
    kind(
        "run_tokens",
        true,
        i18n::MAC_AGENT_RUN_TOKENS,
        i18n::MAC_AGENT_RUN_TOKENS_HINT,
    ),
    kind(
        "day_tokens",
        true,
        i18n::MAC_AGENT_DAY_TOKENS,
        i18n::MAC_AGENT_DAY_TOKENS_HINT,
    ),
    kind(
        "run_rows",
        false,
        i18n::MAC_AGENT_RUN_ROWS,
        i18n::MAC_AGENT_RUN_ROWS_HINT,
    ),
    kind(
        "hour_rows",
        false,
        i18n::MAC_AGENT_HOUR_ROWS,
        i18n::MAC_AGENT_HOUR_ROWS_HINT,
    ),
    kind(
        "batch_rows",
        false,
        i18n::MAC_AGENT_BATCH_ROWS,
        i18n::MAC_AGENT_BATCH_ROWS_HINT,
    ),
];

pub fn limit_kind(key: &str) -> Option<&'static LimitKind> {
    LIMITS.iter().find(|k| k.key == key)
}

/// `n` with its thousands apart.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `$2.00`
pub fn dollars(cents: i64) -> String {
    format!("${}.{:02}", grouped(cents / 100), cents % 100)
}

/// What a run cost: cents, or "under $0.01".
pub fn cost(micro_usd: i64) -> String {
    if micro_usd > 0 && micro_usd < 10_000 {
        return i18n::t(i18n::MAC_AGENT_UNDER_CENT).into();
    }
    dollars((micro_usd + 5_000) / 10_000)
}

/// A stored value as it is typed in its field.
pub fn typed(kind: &LimitKind, value: i64) -> String {
    if kind.money {
        format!("{}.{:02}", value / 100, value % 100)
    } else {
        grouped(value)
    }
}

/// A stored value as it is read.
pub fn said(kind: &LimitKind, value: i64) -> String {
    if kind.money {
        dollars(value)
    } else {
        grouped(value)
    }
}

/// What was typed, as the value to store; or what is wrong with it.
pub fn read(kind: &LimitKind, limit: &Limit, text: &str) -> Result<i64, String> {
    let clean: String = text
        .trim()
        .trim_start_matches('$')
        .chars()
        .filter(|c| !matches!(c, ',' | ' '))
        .collect();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let number = |s: &str| digits(s).then(|| s.parse::<i64>().ok()).flatten();
    let value = if kind.money {
        let (whole, cents) = match clean.split_once('.') {
            Some((whole, cents)) if (1..=2).contains(&cents.len()) => {
                let tens = if cents.len() == 1 { 10 } else { 1 };
                (whole, number(cents).map(|c| c * tens))
            }
            Some(_) => ("", None),
            None => (clean.as_str(), Some(0)),
        };
        number(whole)
            .zip(cents)
            .and_then(|(w, c)| w.checked_mul(100)?.checked_add(c))
    } else {
        number(&clean)
    };
    value
        .filter(|v| (limit.min..=limit.max).contains(v))
        .ok_or_else(|| {
            i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_AGENT_RANGE), "min", said(kind, limit.min)),
                "max",
                said(kind, limit.max),
            )
        })
}

/// The line under a limit's name.
pub fn explain(kind: &LimitKind, limit: &Limit) -> String {
    let standing = match limit.own {
        None => i18n::t(i18n::MAC_AGENT_DEFAULT).into(),
        Some(_) => i18n::fill(
            i18n::t(i18n::MAC_AGENT_CHANGED_HERE),
            "value",
            said(kind, limit.default),
        ),
    };
    i18n::fill(
        &i18n::fill(
            &i18n::fill(i18n::t(i18n::MAC_AGENT_EXPLAIN), "hint", i18n::t(kind.hint)),
            "standing",
            standing,
        ),
        "max",
        said(kind, limit.max),
    )
}

/// What bounds a run, in one sentence; empty when the server says nothing of it.
pub fn bounds(limits: &[Limit]) -> String {
    let of = |key| limits.iter().find(|l| l.key == key).map(|l| l.value);
    let (Some(minutes), Some(cents)) = (of("run_minutes"), of("run_cost_cents")) else {
        return String::new();
    };
    let unit = i18n::t(if minutes == 1 {
        i18n::MAC_AGENT_MINUTE
    } else {
        i18n::MAC_AGENT_MINUTES
    });
    i18n::fill(
        &i18n::fill(
            &i18n::fill(i18n::t(i18n::MAC_AGENT_BOUNDS), "time", grouped(minutes)),
            "unit",
            unit,
        ),
        "money",
        dollars(cents),
    )
}

/// How soon something comes, shortly: "in 5h". Past or imminent: "soon".
pub fn until(at_ms: i64, now_ms: i64) -> String {
    let seconds = (at_ms - now_ms) / 1000;
    match seconds {
        ..60 => i18n::t(i18n::MAC_AGENT_SOON).into(),
        60..3600 => i18n::fill(
            i18n::t(i18n::MAC_AGENT_IN_MINUTES),
            "count",
            (seconds + 30) / 60,
        ),
        3600..86_400 => i18n::fill(
            i18n::t(i18n::MAC_AGENT_IN_HOURS),
            "count",
            (seconds + 1800) / 3600,
        ),
        _ => i18n::fill(
            i18n::t(i18n::MAC_AGENT_IN_DAYS),
            "count",
            (seconds + 43_200) / 86_400,
        ),
    }
}

/// Why a person is asked, and until when.
pub fn reason(approval: &Approval, now_ms: i64) -> String {
    let why = match approval.why.as_str() {
        "external" => i18n::t(i18n::MAC_AGENT_WHY_EXTERNAL),
        "destructive" => i18n::t(i18n::MAC_AGENT_WHY_DESTRUCTIVE),
        "every_write" => i18n::t(i18n::MAC_AGENT_WHY_EVERY_WRITE),
        "limit" => i18n::t(i18n::MAC_AGENT_WHY_LIMIT),
        "changed" => i18n::t(i18n::MAC_AGENT_WHY_CHANGED),
        _ => i18n::t(i18n::MAC_AGENT_WHY_OTHER),
    };
    i18n::fill(
        &i18n::fill(i18n::t(i18n::MAC_AGENT_EXPIRES), "why", why),
        "when",
        until(approval.expires_at, now_ms),
    )
}

/// Rows a batch offers to cover for `approval`; none where a batch cannot be: it covers a
/// run's own changes only.
pub fn batch_offer(approval: &Approval, most: i64) -> Option<i64> {
    let rows = most.min(10);
    (rows > 0 && !approval.hidden && approval.run.is_some() && approval.effect == "write")
        .then_some(rows)
}

pub fn status_word(status: &str) -> &str {
    match status {
        "proposed" => i18n::t(i18n::MAC_AGENT_STATUS_PROPOSED),
        "waiting" => i18n::t(i18n::MAC_AGENT_STATUS_WAITING),
        "allowed" => i18n::t(i18n::MAC_AGENT_STATUS_ALLOWED),
        "done" => i18n::t(i18n::MAC_AGENT_STATUS_DONE),
        "refused" => i18n::t(i18n::MAC_AGENT_STATUS_REFUSED),
        "rejected" => i18n::t(i18n::MAC_AGENT_STATUS_REJECTED),
        "expired" => i18n::t(i18n::MAC_AGENT_STATUS_EXPIRED),
        "failed" => i18n::t(i18n::MAC_AGENT_STATUS_FAILED),
        "undone" => i18n::t(i18n::MAC_AGENT_UNDONE),
        "queued" => i18n::t(i18n::MAC_AGENT_STATUS_QUEUED),
        "running" => i18n::t(i18n::MAC_AGENT_STATUS_RUNNING),
        "cancelled" => i18n::t(i18n::MAC_AGENT_STATUS_CANCELLED),
        other => other,
    }
}

/// Where a run stands: a run a limit ended says so rather than "Failed".
pub fn run_word<'a>(status: &'a str, stopped_by: Option<&str>) -> &'a str {
    match stopped_by {
        Some("run_turns") => i18n::t(i18n::MAC_AGENT_STOP_TURNS),
        Some("run_tokens") => i18n::t(i18n::MAC_AGENT_STOP_TOKENS),
        Some("run_cost_cents") => i18n::t(i18n::MAC_AGENT_STOP_MONEY),
        Some("run_minutes") => i18n::t(i18n::MAC_AGENT_STOP_TIME),
        Some("day_tokens") => i18n::t(i18n::MAC_AGENT_STOP_DAY_TOKENS),
        _ => status_word(status),
    }
}

/// The server's reasons start in lower case, to be read after other words. Alone, they do not.
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// What a run has used, in one line; of its limits while it can still reach them.
pub fn usage(run: &RunDetail) -> String {
    let live = going(&run.status);
    let of = |used: String, limit: String| {
        if live {
            i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_AGENT_USED_OF), "used", used),
                "limit",
                limit,
            )
        } else {
            used
        }
    };
    let (minutes, seconds) = (run.working_ms / 60_000, run.working_ms / 1000 % 60);
    let worked = if minutes > 0 {
        format!("{minutes} min {seconds}s")
    } else {
        format!("{seconds}s")
    };
    [
        run.model.clone(),
        i18n::fill(
            i18n::t(i18n::MAC_AGENT_TURNS),
            "count",
            of(grouped(run.turns), grouped(run.max_turns)),
        ),
        format!(
            "{} tokens",
            of(grouped(run.tokens), grouped(run.max_tokens))
        ),
        of(cost(run.cost_micro_usd), dollars(run.max_cost_cents)),
        i18n::fill(
            i18n::t(i18n::MAC_AGENT_WORKED),
            "time",
            of(worked, format!("{} min", run.max_minutes)),
        ),
    ]
    .join(" \u{b7} ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn limit(min: i64, max: i64, own: Option<i64>) -> Limit {
        Limit {
            key: String::new(),
            value: max,
            own,
            default: 200,
            min,
            max,
        }
    }

    #[test]
    fn money_is_typed_in_dollars_and_kept_in_cents() {
        let money = limit_kind("run_cost_cents").unwrap();
        let range = limit(1, 100_000, None);
        for (text, cents) in [
            ("$1,000.00", 100_000),
            ("0.01", 1),
            ("2.5", 250),
            ("3", 300),
        ] {
            assert_eq!(read(money, &range, text), Ok(cents), "{text}");
        }
        for wrong in ["0", "1000.01", "1.005", "-1", "two", "1.", ".5", ""] {
            assert!(read(money, &range, wrong).is_err(), "{wrong}");
        }
        assert_eq!(typed(money, 205), "2.05");
        let tokens = limit_kind("run_tokens").unwrap();
        assert_eq!(
            read(tokens, &limit(1, 400_000, None), "400,000"),
            Ok(400_000)
        );
        assert_eq!(
            read(tokens, &limit(1, 400_000, None), "1.5"),
            Err("From 1 to 400,000 on this server.".into())
        );
        assert_eq!(
            explain(money, &limit(1, 100_000, Some(50))),
            "US dollars of model calls, at list prices. Default $2.00, changed here; at most \
             $1,000.00 on this server."
        );
    }

    fn approval(effect: &str, run: bool) -> Approval {
        Approval {
            id: Uuid::nil(),
            why: "external".into(),
            summary: String::new(),
            effect: effect.into(),
            run: run.then(Uuid::nil),
            requested_for: Uuid::nil(),
            requested_name: None,
            expires_at: 3 * 86_400_000,
            hidden: false,
        }
    }

    #[test]
    fn a_batch_is_offered_for_a_runs_own_changes_only() {
        let write = approval("write", true);
        assert_eq!(batch_offer(&write, 50), Some(10));
        assert_eq!(batch_offer(&write, 3), Some(3));
        assert_eq!(batch_offer(&write, 0), None);
        assert_eq!(batch_offer(&approval("write", false), 50), None);
        assert_eq!(batch_offer(&approval("external", true), 50), None);
        let hidden = Approval {
            hidden: true,
            ..write
        };
        assert_eq!(batch_offer(&hidden, 50), None);
        assert_eq!(
            reason(&approval("external", true), 0),
            "It leaves Tracklet \u{b7} expires in 3d"
        );
    }

    #[test]
    fn a_run_that_goes_is_measured_against_its_limits() {
        let mut run = RunDetail {
            id: Uuid::nil(),
            status: "waiting".into(),
            model: "m".into(),
            turns: 2,
            tokens: 12_000,
            cost_micro_usd: 48_000,
            working_ms: 65_000,
            max_turns: 20,
            max_tokens: 400_000,
            max_cost_cents: 200,
            max_minutes: 15,
            said: vec![],
        };
        assert_eq!(
            usage(&run),
            "m \u{b7} 2 of 20 turns \u{b7} 12,000 of 400,000 tokens \u{b7} $0.05 of $2.00 \
             \u{b7} 1 min 5s of 15 min worked"
        );
        run.status = "done".into();
        run.working_ms = 4_000;
        assert_eq!(
            usage(&run),
            "m \u{b7} 2 turns \u{b7} 12,000 tokens \u{b7} $0.05 \u{b7} 4s worked"
        );
    }
}
