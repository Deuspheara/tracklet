//! May this call happen now? Decided in code from the caller's grant, the workspace's settings,
//! the effect and how much was written already: nothing a model reads can change the answer.
//!
//! Owns: `Gate`, `Decision`, `Policy`, `Limits`, `Written`, `BatchGrant`, `Refusal`.
//! Limits count rows, not calls. A bounded batch (up to N more rows of one tool in one run,
//! for a while) covers internal writes only: destructive and external calls are approved one by
//! one.
//! Not allowed: IO or the clock: both are given.
use crate::{ActingContext, Effect, Preview};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Rows an agent may write without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// In one run (over MCP: with one key or connected app in the window).
    pub per_run: u32,
    /// For one person in one workspace in the window (an hour).
    pub per_window: u32,
    /// The most a batch may cover.
    pub batch: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            per_run: 5,
            per_window: 20,
            batch: 50,
        }
    }
}

/// A workspace's settings for agents.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub enabled: bool,
    /// Every write needs a person, however small.
    pub confirm_writes: bool,
    /// A tool the workspace trusts: it asks nobody, even for what leaves Tracklet, until the
    /// hourly write limit. What it removes is still asked, and `confirm_writes` wins over it.
    pub unasked: Option<&'static str>,
    /// The run or chat has read text written outside the workspace: nothing but reading
    /// happens without a person, whatever is trusted or granted.
    pub read_outside: bool,
    /// What this call writes holds something a person should see first (`odd`).
    pub odd_text: bool,
    pub limits: Limits,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            enabled: true,
            confirm_writes: false,
            unasked: None,
            read_outside: false,
            odd_text: false,
            limits: Limits::default(),
        }
    }
}

/// Rows written so far, counting this run (or key) and the person's last hour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub in_run: u32,
    pub in_window: u32,
}

/// Up to this many more rows of one tool, in one run, until a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchGrant {
    pub approval: Uuid,
    pub run: Uuid,
    pub tool: String,
    pub rows_left: u32,
    /// Ms since the epoch.
    pub expires_at: i64,
}

impl BatchGrant {
    fn covers(&self, ctx: &ActingContext, tool: &str, rows: u32, now: i64) -> bool {
        ctx.run == Some(self.run)
            && self.tool == tool
            && rows <= self.rows_left
            && now < self.expires_at
    }
}

/// Why a call may not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Agents are switched off in the workspace.
    Off,
    /// The run or key was not allowed to read, or to write.
    NotGranted,
}

impl Refusal {
    pub fn words(self) -> &'static str {
        match self {
            Refusal::Off => "agents are switched off in this workspace",
            Refusal::NotGranted => "this agent was not allowed to do that",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Go ahead; if `from` is given, the rows are taken from that batch.
    Allow {
        from: Option<Uuid>,
    },
    /// A person must approve; why.
    Ask(Ask),
    Deny(Refusal),
}

/// Why a person is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// It leaves Tracklet.
    External,
    Destructive,
    /// The workspace wants every write approved.
    EveryWrite,
    /// It would pass a write limit.
    Limit,
    /// The run has read text written outside the workspace.
    OutsideText,
    /// What it writes holds an unknown address, an image, a key or a block of base64.
    OddText,
}

pub struct Gate {
    pub policy: Policy,
}

impl Gate {
    pub fn decide(
        &self,
        ctx: &ActingContext,
        tool: &str,
        preview: &Preview,
        written: Written,
        grants: &[BatchGrant],
        now: i64,
    ) -> Decision {
        if !self.policy.enabled {
            return Decision::Deny(Refusal::Off);
        }
        let granted = match preview.effect {
            Effect::Read => ctx.grant.read,
            _ => ctx.grant.write,
        };
        if !granted {
            return Decision::Deny(Refusal::NotGranted);
        }
        if self.policy.read_outside && preview.effect != Effect::Read {
            return Decision::Ask(Ask::OutsideText);
        }
        if self.policy.odd_text && preview.effect != Effect::Read {
            return Decision::Ask(Ask::OddText);
        }
        let trusted = self.policy.unasked == Some(tool) && !self.policy.confirm_writes;
        let past_hour =
            written.in_window.saturating_add(preview.rows) > self.policy.limits.per_window;
        match preview.effect {
            Effect::Read => Decision::Allow { from: None },
            Effect::Write | Effect::External if trusted => {
                if past_hour {
                    Decision::Ask(Ask::Limit)
                } else {
                    Decision::Allow { from: None }
                }
            }
            Effect::External => Decision::Ask(Ask::External),
            Effect::Destructive => Decision::Ask(Ask::Destructive),
            Effect::Write => {
                if let Some(grant) = grants
                    .iter()
                    .find(|g| g.covers(ctx, tool, preview.rows, now))
                {
                    return Decision::Allow {
                        from: Some(grant.approval),
                    };
                }
                if self.policy.confirm_writes {
                    return Decision::Ask(Ask::EveryWrite);
                }
                let limits = self.policy.limits;
                let over =
                    written.in_run.saturating_add(preview.rows) > limits.per_run || past_hour;
                if over {
                    Decision::Ask(Ask::Limit)
                } else {
                    Decision::Allow { from: None }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Grant;

    fn ctx(run: Option<Uuid>) -> ActingContext {
        ActingContext {
            workspace: Uuid::nil(),
            on_behalf_of: Uuid::nil(),
            grant: Grant {
                read: true,
                write: true,
            },
            run,
            call: Uuid::nil(),
        }
    }

    fn preview(effect: Effect, rows: u32) -> Preview {
        Preview {
            summary: String::new(),
            effect,
            rows,
            targets: vec![],
        }
    }

    const RUN: Uuid = Uuid::from_u128(1);
    const NOW: i64 = 1_000;

    fn decide(effect: Effect, rows: u32, in_run: u32, in_window: u32) -> Decision {
        let gate = Gate {
            policy: Policy::default(),
        };
        let written = Written { in_run, in_window };
        gate.decide(
            &ctx(Some(RUN)),
            "link",
            &preview(effect, rows),
            written,
            &[],
            NOW,
        )
    }

    const ALLOW: Decision = Decision::Allow { from: None };

    #[test]
    fn reads_pass_and_what_leaves_or_removes_always_asks() {
        assert_eq!(decide(Effect::Read, 0, 99, 99), ALLOW);
        assert_eq!(
            decide(Effect::External, 0, 0, 0),
            Decision::Ask(Ask::External)
        );
        assert_eq!(
            decide(Effect::Destructive, 1, 0, 0),
            Decision::Ask(Ask::Destructive)
        );
    }

    #[test]
    fn rows_are_counted_whatever_the_number_of_calls() {
        assert_eq!(decide(Effect::Write, 5, 0, 0), ALLOW);
        assert_eq!(decide(Effect::Write, 6, 0, 0), Decision::Ask(Ask::Limit));
        // Five small calls, then the sixth.
        for written in 0..5 {
            assert_eq!(decide(Effect::Write, 1, written, written), ALLOW);
        }
        assert_eq!(decide(Effect::Write, 1, 5, 5), Decision::Ask(Ask::Limit));
        // A new run does not reset the hour.
        assert_eq!(decide(Effect::Write, 1, 0, 19), ALLOW);
        assert_eq!(decide(Effect::Write, 1, 0, 20), Decision::Ask(Ask::Limit));
        assert_eq!(
            decide(Effect::Write, u32::MAX, 1, 1),
            Decision::Ask(Ask::Limit)
        );
    }

    #[test]
    fn settings_and_grants_bound_the_caller() {
        let mut policy = Policy {
            confirm_writes: true,
            ..Policy::default()
        };
        let write = preview(Effect::Write, 1);
        let ask = Gate { policy }.decide(&ctx(None), "link", &write, Written::default(), &[], NOW);
        assert_eq!(ask, Decision::Ask(Ask::EveryWrite));
        policy.enabled = false;
        let off = Gate { policy }.decide(&ctx(None), "link", &write, Written::default(), &[], NOW);
        assert_eq!(off, Decision::Deny(Refusal::Off));
        let mut reader = ctx(None);
        reader.grant.write = false;
        let gate = Gate {
            policy: Policy::default(),
        };
        for effect in [Effect::Write, Effect::External, Effect::Destructive] {
            let no = gate.decide(
                &reader,
                "link",
                &preview(effect, 1),
                Written::default(),
                &[],
                NOW,
            );
            assert_eq!(no, Decision::Deny(Refusal::NotGranted), "{effect:?}");
        }
        reader.grant.read = false;
        let no = gate.decide(
            &reader,
            "get",
            &preview(Effect::Read, 0),
            Written::default(),
            &[],
            NOW,
        );
        assert_eq!(no, Decision::Deny(Refusal::NotGranted));
    }

    #[test]
    fn a_trusted_tool_asks_nobody_until_the_hours_limit() {
        let policy = Policy {
            unasked: Some("link"),
            ..Policy::default()
        };
        let try_with = |policy: Policy, tool: &str, effect: Effect, run: u32, hour: u32| {
            let written = Written {
                in_run: run,
                in_window: hour,
            };
            Gate { policy }.decide(&ctx(None), tool, &preview(effect, 1), written, &[], NOW)
        };
        let yes = Decision::Allow { from: None };
        // Past the run's limit, and out of Tracklet.
        assert_eq!(try_with(policy, "link", Effect::Write, 5, 5), yes);
        assert_eq!(try_with(policy, "link", Effect::External, 5, 19), yes);
        for effect in [Effect::Write, Effect::External] {
            assert_eq!(
                try_with(policy, "link", effect, 0, 20),
                Decision::Ask(Ask::Limit)
            );
        }
        assert_eq!(
            try_with(policy, "link", Effect::Destructive, 0, 0),
            Decision::Ask(Ask::Destructive)
        );
        assert_eq!(
            try_with(policy, "other", Effect::External, 0, 0),
            Decision::Ask(Ask::External)
        );
        let strict = Policy {
            confirm_writes: true,
            ..policy
        };
        assert_eq!(
            try_with(strict, "link", Effect::Write, 0, 0),
            Decision::Ask(Ask::EveryWrite)
        );
        assert_eq!(
            try_with(strict, "link", Effect::External, 0, 0),
            Decision::Ask(Ask::External)
        );
        let off = Policy {
            enabled: false,
            ..policy
        };
        assert_eq!(
            try_with(off, "link", Effect::Write, 0, 0),
            Decision::Deny(Refusal::Off)
        );
    }

    #[test]
    fn a_batch_covers_one_tool_in_one_run_for_a_while_and_nothing_that_leaves() {
        let approval = Uuid::from_u128(7);
        let grant = BatchGrant {
            approval,
            run: RUN,
            tool: "link".into(),
            rows_left: 10,
            expires_at: NOW + 1,
        };
        let full = Written {
            in_run: 100,
            in_window: 100,
        };
        let gate = Gate {
            policy: Policy {
                confirm_writes: true,
                ..Policy::default()
            },
        };
        let try_with = |run: Option<Uuid>, tool: &str, effect: Effect, rows: u32, now: i64| {
            gate.decide(
                &ctx(run),
                tool,
                &preview(effect, rows),
                full,
                std::slice::from_ref(&grant),
                now,
            )
        };
        let used = Decision::Allow {
            from: Some(approval),
        };
        assert_eq!(try_with(Some(RUN), "link", Effect::Write, 10, NOW), used);
        let refused = Decision::Ask(Ask::EveryWrite);
        assert_eq!(try_with(Some(RUN), "link", Effect::Write, 11, NOW), refused);
        assert_eq!(try_with(Some(RUN), "other", Effect::Write, 1, NOW), refused);
        assert_eq!(
            try_with(Some(Uuid::from_u128(2)), "link", Effect::Write, 1, NOW),
            refused
        );
        assert_eq!(try_with(None, "link", Effect::Write, 1, NOW), refused);
        assert_eq!(
            try_with(Some(RUN), "link", Effect::Write, 1, NOW + 1),
            refused
        );
        assert_eq!(
            try_with(Some(RUN), "link", Effect::External, 1, NOW),
            Decision::Ask(Ask::External)
        );
        assert_eq!(
            try_with(Some(RUN), "link", Effect::Destructive, 1, NOW),
            Decision::Ask(Ask::Destructive)
        );
    }

    #[test]
    fn after_outside_text_every_change_asks_whatever_is_trusted_or_granted() {
        let run = Uuid::now_v7();
        let gate = Gate {
            policy: Policy {
                unasked: Some("link"),
                read_outside: true,
                ..Policy::default()
            },
        };
        let grant = BatchGrant {
            approval: Uuid::now_v7(),
            run,
            tool: "link".into(),
            rows_left: 10,
            expires_at: 10,
        };
        let decide = |effect| {
            let preview = Preview {
                summary: String::new(),
                effect,
                rows: 1,
                targets: vec![],
            };
            let grants = std::slice::from_ref(&grant);
            gate.decide(
                &ctx(Some(run)),
                "link",
                &preview,
                Written::default(),
                grants,
                0,
            )
        };
        for effect in [Effect::Write, Effect::External, Effect::Destructive] {
            assert_eq!(decide(effect), Decision::Ask(Ask::OutsideText));
        }
        assert_eq!(decide(Effect::Read), Decision::Allow { from: None });
    }
}
