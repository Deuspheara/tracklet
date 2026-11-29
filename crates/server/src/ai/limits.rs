//! The limits of agents: what each is called, what a workspace gets when it set none, and the
//! most the operator of the server lets a workspace set.
//!
//! Owns: `Limit`, `Ceilings`, `Limits`.
//! Not allowed: IO: the environment's values are handed in.
use serde_json::{Map, Value as J};

/// One thing a workspace can limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Turns of the model in a run.
    RunTurns,
    /// Tokens a run uses.
    RunTokens,
    /// What a run's model calls cost, in US cents.
    RunCost,
    /// How long a run works, in minutes; waiting for a person's approval is not counted.
    RunMinutes,
    /// Tokens the runs of a workspace use in a day.
    DayTokens,
    /// Rows a run (or a key in an hour) writes before a person is asked.
    RunRows,
    /// Rows written for one person in an hour before a person is asked.
    HourRows,
    /// Rows one approved batch can cover.
    BatchRows,
}

impl Limit {
    pub const ALL: [Limit; 8] = [
        Limit::RunTurns,
        Limit::RunTokens,
        Limit::RunCost,
        Limit::RunMinutes,
        Limit::DayTokens,
        Limit::RunRows,
        Limit::HourRows,
        Limit::BatchRows,
    ];

    /// Its name in the API, in the database and in what stopped a run.
    pub fn key(self) -> &'static str {
        match self {
            Limit::RunTurns => "run_turns",
            Limit::RunTokens => "run_tokens",
            Limit::RunCost => "run_cost_cents",
            Limit::RunMinutes => "run_minutes",
            Limit::DayTokens => "day_tokens",
            Limit::RunRows => "run_rows",
            Limit::HourRows => "hour_rows",
            Limit::BatchRows => "batch_rows",
        }
    }

    pub fn of_key(key: &str) -> Option<Limit> {
        Limit::ALL.into_iter().find(|l| l.key() == key)
    }

    /// The environment variable holding the operator's maximum.
    pub fn variable(self) -> &'static str {
        match self {
            Limit::RunTurns => "AI_MAX_RUN_TURNS",
            Limit::RunTokens => "AI_MAX_RUN_TOKENS",
            Limit::RunCost => "AI_MAX_RUN_COST_CENTS",
            Limit::RunMinutes => "AI_MAX_RUN_MINUTES",
            Limit::DayTokens => "AI_MAX_DAY_TOKENS",
            Limit::RunRows => "AI_MAX_RUN_ROWS",
            Limit::HourRows => "AI_MAX_HOUR_ROWS",
            Limit::BatchRows => "AI_MAX_BATCH_ROWS",
        }
    }

    /// What holds where nobody said otherwise.
    pub fn default_value(self) -> i64 {
        match self {
            Limit::RunTurns => 20,
            Limit::RunTokens => 400_000,
            Limit::RunCost => 200,
            Limit::RunMinutes => 15,
            Limit::DayTokens => 2_000_000,
            Limit::RunRows => 5,
            Limit::HourRows => 20,
            Limit::BatchRows => 50,
        }
    }

    /// The smallest it can be set to. No rows without asking is a choice; no turns is not.
    pub fn least(self) -> i64 {
        match self {
            Limit::RunRows | Limit::HourRows => 0,
            _ => 1,
        }
    }

    /// The largest an operator can allow: what the rows and sums can hold.
    const MOST: i64 = 1_000_000_000;
}

/// The most a workspace of this server can set each limit to.
#[derive(Clone, Copy, Debug)]
pub struct Ceilings([i64; Limit::ALL.len()]);

impl Default for Ceilings {
    /// Without a word from the operator, no workspace can pass the defaults.
    fn default() -> Self {
        Ceilings(Limit::ALL.map(Limit::default_value))
    }
}

impl Ceilings {
    /// From the `AI_MAX_*` variables `var` answers. A server told to bound spending must not
    /// start with another bound because a number was mistyped: that stops it.
    pub fn from_vars(var: &impl Fn(&str) -> Option<String>) -> Self {
        let mut ceilings = Ceilings::default();
        for limit in Limit::ALL {
            let name = limit.variable();
            let Some(value) = var(name).filter(|v| !v.trim().is_empty()) else {
                continue;
            };
            let number = value.trim().parse::<i64>().ok();
            let number = number.filter(|n| (limit.least()..=Limit::MOST).contains(n));
            assert!(
                number.is_some(),
                "{name}={value} is not a whole number from {} to {}",
                limit.least(),
                Limit::MOST
            );
            ceilings.0[limit as usize] = number.unwrap_or_default();
        }
        ceilings
    }

    pub fn get(&self, limit: Limit) -> i64 {
        self.0[limit as usize]
    }
}

/// The limits that hold in one workspace.
#[derive(Clone, Copy, Debug)]
pub struct Limits([i64; Limit::ALL.len()]);

impl Default for Limits {
    fn default() -> Self {
        Limits::of(&Map::new(), &Ceilings::default())
    }
}

impl Limits {
    /// What the workspace set (`own`), or the default, never above the operator's maximum. A
    /// maximum lowered after a workspace set more holds at once.
    pub fn of(own: &Map<String, J>, ceilings: &Ceilings) -> Self {
        Limits(Limit::ALL.map(|limit| {
            let set = own.get(limit.key()).and_then(J::as_i64);
            let wanted = set.unwrap_or_else(|| limit.default_value());
            wanted.min(ceilings.get(limit)).max(limit.least())
        }))
    }

    pub fn get(&self, limit: Limit) -> i64 {
        self.0[limit as usize]
    }

    /// For the gate.
    pub fn writes(&self) -> tools::Limits {
        let rows = |limit| u32::try_from(self.get(limit)).unwrap_or(u32::MAX);
        tools::Limits {
            per_run: rows(Limit::RunRows),
            per_window: rows(Limit::HourRows),
            batch: rows(Limit::BatchRows),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn own(value: J) -> Map<String, J> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn a_workspace_sets_within_the_operators_maximums() {
        let ceilings = Ceilings::from_vars(&|name| match name {
            "AI_MAX_RUN_TOKENS" => Some("900000".into()),
            "AI_MAX_RUN_COST_CENTS" => Some(" 50 ".into()),
            _ => None,
        });
        let set = own(json!({ "run_tokens": 700_000, "run_turns": 500, "hour_rows": 0 }));
        let limits = Limits::of(&set, &ceilings);
        assert_eq!(limits.get(Limit::RunTokens), 700_000);
        // Above the maximum the operator left at the default.
        assert_eq!(limits.get(Limit::RunTurns), 20);
        // A maximum under the default bounds the default.
        assert_eq!(limits.get(Limit::RunCost), 50);
        assert_eq!(limits.get(Limit::HourRows), 0);
        assert_eq!(limits.writes().per_window, 0);
        assert_eq!(limits.writes().batch, 50);
    }

    #[test]
    fn nothing_set_is_as_before() {
        let limits = Limits::default();
        assert_eq!(limits.writes(), tools::Limits::default());
        assert_eq!(limits.get(Limit::RunTurns), 20);
        assert_eq!(limits.get(Limit::RunTokens), 400_000);
        assert_eq!(limits.get(Limit::DayTokens), 2_000_000);
        for limit in Limit::ALL {
            assert_eq!(Limit::of_key(limit.key()), Some(limit));
        }
    }

    #[test]
    #[should_panic(expected = "AI_MAX_RUN_COST_CENTS=2.50")]
    fn a_mistyped_maximum_stops_the_server() {
        Ceilings::from_vars(&|name| (name == "AI_MAX_RUN_COST_CENTS").then(|| "2.50".into()));
    }
}
