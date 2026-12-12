//! Who may reach what through agents, beyond what the product's own permissions say: the
//! workspace's rule for the pull requests of its connected repositories.
//!
//! Owns: `PullAccess`, `pull_requests`.
//! Not allowed: writing, or answering from anything the caller says about itself: the role,
//! the teams and the rule are read at each call.
use crate::authz::{is_admin, is_full_member};
use crate::state::AppState;
#[cfg(test)]
use model::{ROLE_ADMIN, ROLE_MEMBER};
use serde::{Deserialize, Serialize};
use sync_server::AuthCtx;
use tools::ToolError;

/// Who may have an agent read and link pull requests. Admins and owners always may, guests
/// never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullAccess {
    /// Also members of a team GitHub is switched on for. A workspace's connections reach their
    /// repositories for all those teams alike: there is no list of repositories per team.
    #[default]
    GithubTeams,
    /// Also every member.
    Members,
    /// Nobody else.
    Admins,
}

impl PullAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            PullAccess::GithubTeams => "github_teams",
            PullAccess::Members => "members",
            PullAccess::Admins => "admins",
        }
    }

    /// As stored. Anything else reads as the narrowest rule.
    pub fn stored(text: &str) -> Self {
        match text {
            "github_teams" => PullAccess::GithubTeams,
            "members" => PullAccess::Members,
            _ => PullAccess::Admins,
        }
    }

    /// Whether someone with `role`, in a team GitHub is switched on for or not, may.
    fn admits(self, role: Option<i64>, in_github_team: bool) -> Result<(), &'static str> {
        let Some(role) = role.filter(|r| is_full_member(*r)) else {
            return Err("only members read connected repositories");
        };
        match self {
            _ if is_admin(role) => Ok(()),
            PullAccess::Members => Ok(()),
            PullAccess::GithubTeams if in_github_team => Ok(()),
            PullAccess::GithubTeams => Err(
                "in this workspace, only admins and members of a team with GitHub switched on \
                 have agents read pull requests",
            ),
            PullAccess::Admins => {
                Err("in this workspace, only admins have agents read pull requests")
            }
        }
    }
}

/// May the person `ctx` acts for reach the workspace's pull requests through an agent?
pub async fn pull_requests(st: &AppState, ctx: &AuthCtx) -> Result<(), ToolError> {
    let unavailable = |e: &dyn std::fmt::Display| {
        tracing::warn!(error = %e, "the pull request rule could not be read");
        ToolError::Unavailable("it could not be done just now".into())
    };
    let principal = st
        .engine
        .principal(ctx)
        .await
        .map_err(|e| unavailable(&e))?;
    let rule = super::settings::load(st, ctx.workspace_id)
        .await
        .map_err(|e| unavailable(&e))?
        .pull_requests;
    // The person's groups hold their teams (and ids that are no team's).
    let in_github_team = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM github_team_rules
               WHERE workspace_id = $1 AND enabled AND team_id = ANY($2)) AS "yes!""#,
        ctx.workspace_id,
        &principal.groups
    )
    .fetch_one(&st.pg)
    .await
    .map_err(|e| unavailable(&e))?;
    rule.admits(principal.role, in_github_team)
        .map_err(|why| ToolError::Forbidden(why.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{ROLE_GUEST, ROLE_OWNER};

    #[test]
    fn each_rule_widens_the_next_and_guests_never_pass() {
        use PullAccess::*;
        for rule in [Admins, GithubTeams, Members] {
            for in_team in [false, true] {
                assert!(rule.admits(None, in_team).is_err());
                assert!(rule.admits(Some(ROLE_GUEST), in_team).is_err());
                assert!(rule.admits(Some(ROLE_ADMIN), in_team).is_ok());
                assert!(rule.admits(Some(ROLE_OWNER), in_team).is_ok());
            }
            assert_eq!(PullAccess::stored(rule.as_str()), rule);
        }
        let member = Some(ROLE_MEMBER);
        assert!(Admins.admits(member, true).is_err());
        assert!(GithubTeams.admits(member, false).is_err());
        assert!(GithubTeams.admits(member, true).is_ok());
        assert!(Members.admits(member, false).is_ok());
        assert_eq!(PullAccess::stored("anything"), Admins);
        assert_eq!(PullAccess::default(), GithubTeams);
    }
}
