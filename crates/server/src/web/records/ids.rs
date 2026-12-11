//! Rows whose id is derived from what they are about, so that writing one twice meets the same
//! row on every client.
//!
//! Owns: `derived`.
use model::*;
use uuid::Uuid;

/// The id a new `model` row with these fields must have, when its id is not free.
pub fn derived(model: ModelKind, workspace: Uuid, fields: &Fields) -> Option<Uuid> {
    use ModelKind as K;
    let id = |name: &str| fields.get(name).and_then(Value::as_id);
    let team = || id("team_id");
    Some(match model {
        K::TeamEstimate => team_estimate_id(team()?),
        K::CycleRule => cycle_rule_id(team()?),
        K::TeamAutomation => team_automation_id(team()?),
        K::TeamTriage => team_triage_id(team()?),
        K::TeamDisplay => team_display_id(team()?),
        K::TeamProfile => team_profile_id(team()?),
        K::CycleAutoAdd => cycle_auto_add_id(team()?),
        K::CycleNote => cycle_note_id(id("cycle_id")?),
        K::CycleArchive => cycle_archive_id(id("cycle_id")?),
        K::IssueMilestone => issue_milestone_id(id("issue_id")?),
        K::IssueTrash => issue_trash_id(id("issue_id")?),
        K::IssueTriage => issue_triage_id(id("issue_id")?),
        K::NotificationState => notification_state_id(id("notification_id")?),
        K::ProjectPlan => project_plan_id(id("project_id")?),
        K::ProjectIcon => project_icon_id(id("project_id")?),
        K::UserAvatar => user_avatar_id(id("user_id")?),
        K::UserBlock => user_block_id(id("user_id")?, id("blocked_id")?),
        K::ProjectDependency => project_dependency_id(id("blocker_id")?, id("project_id")?),
        K::InitiativePlan => initiative_plan_id(id("initiative_id")?),
        K::InitiativeProject => initiative_project_id(id("initiative_id")?, id("project_id")?),
        K::Reminder => reminder_id(id("user_id")?, id("issue_id")?),
        K::EmailPrefs => email_prefs_id(id("user_id")?),
        K::Favorite => favorite_row_id(
            id("user_id")?,
            fields.get("kind").and_then(Value::as_int)?,
            id("target_id")?,
        ),
        K::DocumentSubscription => document_subscription_id(id("user_id")?, id("document_id")?),
        K::IssueSubscription => issue_subscription_id(id("user_id")?, id("issue_id")?),
        // Memberships follow the server's own convention (`auth`).
        K::Membership => {
            let user = id("user_id")?;
            let name = match team() {
                Some(team) => format!("{team}/member/{user}"),
                None => format!("{user}/ws"),
            };
            Uuid::new_v5(&NS, name.as_bytes())
        }
        K::Workspace => workspace,
        _ => return None,
    })
}
