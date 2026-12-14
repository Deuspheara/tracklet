//! The agent endpoints (`crates/server/src/ai/api.rs`): what waits for a person, what agents
//! did, runs and what they used, the workspace's rules and limits, and the actions on them.
//!
//! Owns: `AgentOverview`, `AgentRules`, `Limit`, `PullAccess`, `Approval`, `Call`, `Run`,
//! `RunDetail`, `RulesChange` and the matching `ApiClient` methods.
//! Not allowed: rendering, or wording what is shown.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

/// Who may have an agent read and link pull requests; admins always may.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullAccess {
    GithubTeams,
    Members,
    Admins,
}

impl PullAccess {
    pub const ALL: [PullAccess; 3] = [
        PullAccess::GithubTeams,
        PullAccess::Members,
        PullAccess::Admins,
    ];

    /// As the server names it.
    pub fn key(self) -> &'static str {
        match self {
            PullAccess::GithubTeams => "github_teams",
            PullAccess::Members => "members",
            PullAccess::Admins => "admins",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PullAccess::GithubTeams => i18n::t(i18n::MAC_SERVICES_TEAMS_THAT_USE_GITHUB),
            PullAccess::Members => i18n::t(i18n::MAC_SERVICES_EVERY_MEMBER),
            PullAccess::Admins => i18n::t(i18n::MAC_SERVICES_ADMINS_ONLY),
        }
    }
}

/// One limit of the workspace's agents.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub key: String,
    /// The one that holds.
    pub value: i64,
    /// What the workspace set itself, if it did.
    pub own: Option<i64>,
    pub default: i64,
    pub min: i64,
    /// The most the server's operator allows.
    pub max: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentRules {
    pub enabled: bool,
    pub confirm_writes: bool,
    pub pull_requests: PullAccess,
    /// Linking a pull request, and the comment that comes with it, asks nobody. `None`: the
    /// server has no such rule.
    pub link_without_approval: Option<bool>,
    /// The most one batch covers.
    pub batch: i64,
    pub limits: Vec<Limit>,
}

impl AgentRules {
    pub fn limit(&self, key: &str) -> Option<&Limit> {
        self.limits.iter().find(|l| l.key == key)
    }
}

/// Something an agent waits to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub id: Uuid,
    pub why: String,
    pub summary: String,
    /// `write`, `external` or `destructive`.
    pub effect: String,
    /// The run it belongs to; none for a call with a key.
    pub run: Option<Uuid>,
    pub requested_for: Uuid,
    pub requested_name: Option<String>,
    pub expires_at: i64,
    /// About an issue the viewer cannot read: it may be refused, not approved.
    pub hidden: bool,
}

/// Something an agent did, or tried to.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: Uuid,
    pub tool: String,
    pub status: String,
    pub summary: Option<String>,
    pub problem: Option<String>,
    pub on_behalf_of: Uuid,
    pub on_behalf_name: Option<String>,
    pub can_undo: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub id: Uuid,
    pub prompt: String,
    pub status: String,
    pub summary: Option<String>,
    pub problem: Option<String>,
    /// The limit that ended it, by name.
    pub stopped_by: Option<String>,
    /// Credits used; `None` from a server that does not count them.
    pub cost_credits: Option<i64>,
    pub created_at: i64,
}

impl Run {
    /// May still do something.
    pub fn going(&self) -> bool {
        going(&self.status)
    }
}

pub fn going(status: &str) -> bool {
    matches!(status, "queued" | "running" | "waiting")
}

/// What a run said and used.
#[derive(Clone, Debug, PartialEq)]
pub struct RunDetail {
    pub id: Uuid,
    pub status: String,
    pub model: String,
    pub turns: i64,
    pub tokens: i64,
    /// Credits used; `None` from a server that does not count them.
    pub cost_credits: Option<i64>,
    /// Without the waits for approval.
    pub working_ms: i64,
    pub max_turns: i64,
    pub max_tokens: i64,
    pub max_cost_cents: i64,
    pub max_minutes: i64,
    /// Who (`user` or `assistant`) and what.
    pub said: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentOverview {
    pub rules: AgentRules,
    /// Why no run can start here.
    pub runs_unavailable: Option<String>,
    pub approvals: Vec<Approval>,
    pub calls: Vec<Call>,
    pub runs: Vec<Run>,
}

/// What an admin changes; the rest stays.
#[derive(Clone, Debug, PartialEq)]
pub enum RulesChange {
    Enabled(bool),
    ConfirmWrites(bool),
    PullRequests(PullAccess),
    LinkWithoutApproval(bool),
    /// `None`: back to the default.
    Limit(String, Option<i64>),
}

pub(super) fn id_of(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}

pub(super) fn text(v: &Value) -> Option<String> {
    v.as_str().map(Into::into)
}

/// Why a run failed. An older server words its spend limit in money, which is never shown: the
/// app says the limit was reached in its own words.
pub(super) fn problem(v: &Value) -> Option<String> {
    let said = text(v)?;
    if said.starts_with("the run reached its money limit of ") {
        return Some(crate::i18n::t(crate::i18n::MAC_AGENT_STOP_MONEY).into());
    }
    Some(said)
}

/// Every entry of the list `v`, or nothing if one cannot be read.
pub(super) fn list<T>(v: &Value, one: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    v.as_array()?.iter().map(one).collect()
}

pub(super) fn parse_limit(v: &Value) -> Option<Limit> {
    Some(Limit {
        key: text(&v["key"])?,
        value: v["value"].as_i64()?,
        own: v["own"].as_i64(),
        default: v["default"].as_i64()?,
        min: v["min"].as_i64()?,
        max: v["max"].as_i64()?,
    })
}

fn parse_rules(v: &Value) -> Option<AgentRules> {
    let access = v["pull_request_access"].as_str()?;
    Some(AgentRules {
        enabled: v["enabled"].as_bool()?,
        confirm_writes: v["confirm_writes"].as_bool()?,
        // A rule this build does not know reads as the narrowest.
        pull_requests: PullAccess::ALL
            .into_iter()
            .find(|a| a.key() == access)
            .unwrap_or(PullAccess::Admins),
        link_without_approval: v["link_without_approval"].as_bool(),
        batch: v["batch"].as_i64()?,
        limits: list(&v["limits"], parse_limit)?,
    })
}

pub(super) fn parse_approval(v: &Value) -> Option<Approval> {
    Some(Approval {
        id: id_of(&v["id"])?,
        why: text(&v["why"])?,
        summary: text(&v["summary"])?,
        effect: text(&v["effect"])?,
        run: id_of(&v["run_id"]),
        requested_for: id_of(&v["requested_for"])?,
        requested_name: text(&v["requested_name"]),
        expires_at: v["expires_at"].as_i64()?,
        hidden: v["hidden"].as_bool().unwrap_or(false),
    })
}

fn parse_call(v: &Value) -> Option<Call> {
    Some(Call {
        id: id_of(&v["id"])?,
        tool: text(&v["tool"])?,
        status: text(&v["status"])?,
        summary: text(&v["summary"]),
        problem: problem(&v["problem"]),
        on_behalf_of: id_of(&v["on_behalf_of"])?,
        on_behalf_name: text(&v["on_behalf_name"]),
        can_undo: v["can_undo"].as_bool()?,
        created_at: v["created_at"].as_i64()?,
    })
}

fn parse_run(v: &Value) -> Option<Run> {
    Some(Run {
        id: id_of(&v["id"])?,
        prompt: text(&v["prompt"])?,
        status: text(&v["status"])?,
        summary: text(&v["summary"]),
        problem: problem(&v["problem"]),
        stopped_by: text(&v["stopped_by"]),
        cost_credits: v["cost_credits"].as_i64(),
        created_at: v["created_at"].as_i64()?,
    })
}

fn parse_overview(v: &Value) -> Option<AgentOverview> {
    Some(AgentOverview {
        rules: parse_rules(&v["settings"])?,
        runs_unavailable: text(&v["runs_unavailable"]),
        approvals: list(&v["approvals"], parse_approval)?,
        calls: list(&v["calls"], parse_call)?,
        runs: list(&v["runs"], parse_run)?,
    })
}

fn parse_detail(v: &Value) -> Option<RunDetail> {
    let limit = |name: &str| v["limits"][name].as_i64();
    Some(RunDetail {
        id: id_of(&v["id"])?,
        status: text(&v["status"])?,
        model: text(&v["model"])?,
        turns: v["turns"].as_i64()?,
        tokens: v["tokens"].as_i64()?,
        cost_credits: v["cost_credits"].as_i64(),
        working_ms: v["working_ms"].as_i64()?,
        max_turns: limit("run_turns")?,
        max_tokens: limit("run_tokens")?,
        max_cost_cents: limit("run_cost_cents")?,
        max_minutes: limit("run_minutes")?,
        said: list(&v["said"], |line| {
            Some((text(&line["role"])?, text(&line["text"])?))
        })?,
    })
}

impl ApiClient {
    pub(super) fn ai(&self, tail: &str) -> String {
        format!("/workspaces/{}/ai{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/ai`.
    pub fn ai_overview(&self) -> impl Future<Output = Result<AgentOverview, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me.call(Method::GET, me.ai(""), None).await?;
            parse_overview(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `GET .../ai/runs/{run}`.
    pub fn ai_run(&self, run: Uuid) -> impl Future<Output = Result<RunDetail, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.ai(&format!("/runs/{run}"));
            let j = me.call(Method::GET, path, None).await?;
            parse_detail(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `POST .../ai/runs`.
    pub fn ai_start(&self, prompt: String) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let body = json!({ "prompt": prompt });
            me.call(Method::POST, me.ai("/runs"), Some(body))
                .await
                .map(|_| ())
        }
    }

    /// `POST .../ai/runs/{run}/cancel`.
    pub fn ai_cancel(&self, run: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.ai(&format!("/runs/{run}/cancel"));
            me.call(Method::POST, path, None).await.map(|_| ())
        }
    }

    /// `POST .../ai/approvals/{approval}`. `Ok(true)`: what it touches changed since it was
    /// shown, so nothing was done and it asks again as it is now.
    pub fn ai_decide(
        &self,
        approval: Uuid,
        approve: bool,
        batch: Option<i64>,
    ) -> impl Future<Output = Result<bool, String>> + use<> {
        let me = self.clone();
        async move {
            let mut body = json!({ "approve": approve });
            if let Some(rows) = batch {
                body["batch"] = json!(rows);
            }
            let path = me.ai(&format!("/approvals/{approval}"));
            let j = me.call(Method::POST, path, Some(body)).await?;
            Ok(j["decided"] == "changed")
        }
    }

    /// `POST .../ai/calls/{call}/undo`.
    pub fn ai_undo(&self, call: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.ai(&format!("/calls/{call}/undo"));
            me.call(Method::POST, path, None).await.map(|_| ())
        }
    }

    /// `PUT .../ai/settings`: `change`, keeping the switches as `rules` has them.
    pub fn ai_set_rules(
        &self,
        rules: &AgentRules,
        change: RulesChange,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        let mut body = json!({
            "enabled": rules.enabled,
            "confirm_writes": rules.confirm_writes,
        });
        match change {
            RulesChange::Enabled(on) => body["enabled"] = json!(on),
            RulesChange::ConfirmWrites(on) => body["confirm_writes"] = json!(on),
            RulesChange::PullRequests(access) => {
                body["pull_request_access"] = json!(access.key());
            }
            RulesChange::LinkWithoutApproval(on) => {
                body["link_without_approval"] = json!(on);
            }
            RulesChange::Limit(key, value) => body["limits"] = json!({ key: value }),
        }
        async move {
            me.call(Method::PUT, me.ai("/settings"), Some(body))
                .await
                .map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_servers_words_in_money_are_not_shown() {
        let said = |words: &str| problem(&Value::from(words));
        let money = said("the run reached its money limit of $2.05").unwrap();
        assert!(!money.contains('$'), "{money}");
        assert_eq!(
            said("the model is away").as_deref(),
            Some("the model is away")
        );
    }

    #[test]
    fn parses_the_overview_and_refuses_what_it_cannot_read() {
        let id = Uuid::from_u128(1);
        let j = json!({
            "settings": {
                "enabled": true, "confirm_writes": false, "batch": 50,
                "pull_request_access": "something new",
                "limits": [{"key": "run_rows", "value": 5, "own": null, "default": 5,
                            "min": 0, "max": 5}],
            },
            "runs_unavailable": null,
            "approvals": [{
                "id": id, "why": "external", "summary": "s", "effect": "external",
                "run_id": null, "requested_for": id, "requested_name": "Ada",
                "expires_at": 9, "hidden": false,
            }],
            "calls": [],
            "runs": [{
                "id": id, "prompt": "p", "status": "waiting", "summary": null,
                "problem": null, "stopped_by": null, "cost_credits": 3, "created_at": 1,
            }],
        });
        let overview = parse_overview(&j).unwrap();
        assert_eq!(overview.rules.pull_requests, PullAccess::Admins);
        assert_eq!(overview.rules.limit("run_rows").unwrap().max, 5);
        assert!(overview.runs[0].going());
        assert_eq!(overview.approvals[0].run, None);
        let mut broken = j.clone();
        broken["approvals"][0]["id"] = json!("not an id");
        assert!(parse_overview(&broken).is_none(), "nothing is half shown");
        assert!(parse_overview(&Value::Null).is_none());
    }
}
