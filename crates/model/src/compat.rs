//! Compatibility with clients built before the newest models.
//!
//! Owns: `ClientSchema` (the models and notification kinds a peer of a schema hash understands).
//! Invariant: a model added after `LEGACY_MODELS` is appended at the end of `ALL_METAS`, so every
//! older schema is a prefix of the current one. Changing an existing model changes the hash of the
//! prefix too, which keeps rejecting peers that could not decode the rows.
//! Not allowed: filtering (the server does that with `ClientSchema::understands`).
use crate::entities::{ALL_METAS, NOTIFICATION_DOCUMENT, NOTIFICATION_REACTION};
use crate::git::{EXTERNAL_HISTORY_FIELD, GIT_HISTORY_FIELD};
use crate::meta::{ModelKind, ModelMeta, compute_schema_hash};
use crate::value::{Fields, Value};

/// Models of the oldest schema still served (the last release before `Reaction`).
pub const LEGACY_MODELS: usize = 23;

/// The models one peer can decode: the first `n` entries of `ALL_METAS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientSchema(usize);

impl ClientSchema {
    /// Everything this build knows.
    pub const CURRENT: ClientSchema = ClientSchema(ALL_METAS.len());
    /// The oldest schema still served; also assumed for HTTP requests that name no schema.
    pub const LEGACY: ClientSchema = ClientSchema(LEGACY_MODELS);

    fn metas(self) -> &'static [&'static ModelMeta] {
        &ALL_METAS[..self.0]
    }

    /// Schema hash a peer of this schema sends.
    pub fn hash(self) -> u64 {
        compute_schema_hash(self.metas())
    }

    /// The schema behind `hash`, `None` when it is not a compatible one.
    pub fn of_hash(hash: u64) -> Option<ClientSchema> {
        (LEGACY_MODELS..=ALL_METAS.len())
            .rev()
            .map(ClientSchema)
            .find(|s| s.hash() == hash)
    }

    /// Whether the peer can decode rows and actions of `kind`.
    pub fn knows(self, kind: ModelKind) -> bool {
        (kind as usize) < self.0
    }

    /// Whether the peer should be sent a row or action of `kind` carrying `fields`: it knows the
    /// model, and a notification about reactions only goes to builds that can word it (they
    /// shipped together with issue templates; older ones would call it "completed").
    pub fn understands(self, kind: ModelKind, fields: &Fields) -> bool {
        let reaction_notice = kind == ModelKind::Notification
            && fields.get("kind") == Some(&Value::Int(NOTIFICATION_REACTION));
        // So does a notification about a document, whose `issue_id` names no issue.
        let document_notice = kind == ModelKind::Notification
            && fields.get("kind") == Some(&Value::Int(NOTIFICATION_DOCUMENT));
        // Activity about a GitHub link shipped with the links themselves.
        let history_of = |field: &str| {
            kind == ModelKind::IssueHistory
                && fields.get("field").and_then(Value::as_str) == Some(field)
        };
        let link_history = history_of(GIT_HISTORY_FIELD);
        // And activity about other products' links with theirs (ADR 0031).
        let external_history = history_of(EXTERNAL_HISTORY_FIELD);
        self.knows(kind)
            && (!reaction_notice || self.knows(ModelKind::IssueTemplate))
            && (!link_history || self.knows(ModelKind::GitLink))
            && (!external_history || self.knows(ModelKind::ExternalLink))
            && (!document_notice || self.knows(ModelKind::Document))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::SCHEMA_HASH;

    /// The hash shipped before reactions: old desktop builds send exactly this in `Hello`.
    const BEFORE_REACTIONS: u64 = 0xc6eb_bcf6_ba1c_8080;

    #[test]
    fn the_previous_release_is_still_recognised() {
        assert_eq!(ClientSchema::LEGACY.hash(), BEFORE_REACTIONS);
        assert_eq!(
            ClientSchema::of_hash(BEFORE_REACTIONS),
            Some(ClientSchema::LEGACY)
        );
        assert_eq!(
            ClientSchema::of_hash(SCHEMA_HASH),
            Some(ClientSchema::CURRENT)
        );
        assert_eq!(ClientSchema::of_hash(1), None);
    }

    /// The hash shipped with reactions and before issue templates.
    const BEFORE_TEMPLATES: u64 = 0x6e0f_1fcc_093e_72b8;

    #[test]
    fn a_release_without_templates_is_served_and_sent_no_reaction_notice() {
        let old = ClientSchema::of_hash(BEFORE_TEMPLATES).expect("still recognised");
        assert!(old.knows(ModelKind::Reaction) && !old.knows(ModelKind::IssueTemplate));
        let mut f = Fields::new();
        f.insert("kind".into(), Value::Int(NOTIFICATION_REACTION));
        for peer in [old, ClientSchema::LEGACY] {
            assert!(!peer.understands(ModelKind::Notification, &f));
            assert!(peer.understands(ModelKind::Issue, &f));
            assert!(peer.understands(ModelKind::Notification, &Fields::new()));
        }
        assert!(ClientSchema::CURRENT.understands(ModelKind::Notification, &f));
    }

    /// The hash shipped with issue templates and before initiatives.
    const BEFORE_INITIATIVES: u64 = 0xf4a2_6a00_b550_e017;

    #[test]
    fn a_release_without_initiatives_is_served_and_sent_none_of_them() {
        let old = ClientSchema::of_hash(BEFORE_INITIATIVES).expect("still recognised");
        assert!(old.knows(ModelKind::IssueTemplate));
        for kind in [
            ModelKind::Initiative,
            ModelKind::InitiativeProject,
            ModelKind::InitiativeUpdate,
        ] {
            assert!(!old.knows(kind) && ClientSchema::CURRENT.knows(kind));
        }
    }

    /// The hash shipped with pull request links and before issue activity.
    const BEFORE_ACTIVITY: u64 = 0xdf10_4c86_786b_4740;

    #[test]
    fn a_release_without_issue_activity_is_served_and_sent_none() {
        let old = ClientSchema::of_hash(BEFORE_ACTIVITY).expect("still recognised");
        assert!(old.knows(ModelKind::GitLink) && !old.knows(ModelKind::IssueActivity));
        assert!(!old.understands(ModelKind::IssueActivity, &Fields::new()));
        assert!(ClientSchema::CURRENT.understands(ModelKind::IssueActivity, &Fields::new()));
    }

    #[test]
    fn team_automation_is_appended_after_issue_activity() {
        assert!(ModelKind::TeamAutomation as usize > ModelKind::IssueActivity as usize);
        let old = ClientSchema::of_hash(BEFORE_ACTIVITY).expect("still recognised");
        assert!(!old.knows(ModelKind::TeamAutomation) && !old.knows(ModelKind::IssueTrash));
        assert!(!old.knows(ModelKind::TeamTriage) && !old.knows(ModelKind::IssueTriage));
        assert!(!old.knows(ModelKind::TeamDisplay));
        assert!(!old.knows(ModelKind::ProjectPlan) && !old.knows(ModelKind::ProjectDependency));
        assert!(!old.knows(ModelKind::RecurringIssue) && !old.knows(ModelKind::Reminder));
        assert!(!old.knows(ModelKind::EmailPrefs) && !old.knows(ModelKind::Document));
        assert!(!old.knows(ModelKind::SavedDraft));
        assert!(!old.knows(ModelKind::CycleAutoAdd) && !old.knows(ModelKind::CycleNote));
        assert!(!old.knows(ModelKind::InitiativePlan) && !old.knows(ModelKind::Dashboard));
        assert!(!old.knows(ModelKind::TeamProfile) && !old.knows(ModelKind::CycleArchive));
        assert!(!old.knows(ModelKind::Favorite));
        assert!(!old.knows(ModelKind::UserAvatar) && !old.knows(ModelKind::ProjectIcon));
        assert!(!old.knows(ModelKind::UserBlock));
    }

    /// The hash shipped with favorites and before other products' links (Mac 0.2.0-beta.1).
    const BEFORE_EXTERNAL_LINKS: u64 = 0x1461_8f9e_70db_0bb9;

    #[test]
    fn a_release_without_external_links_is_served_and_sent_none() {
        let old = ClientSchema::of_hash(BEFORE_EXTERNAL_LINKS).expect("still recognised");
        assert!(old.knows(ModelKind::Favorite) && !old.knows(ModelKind::ExternalLink));
        let mut history = Fields::new();
        history.insert("field".into(), Value::Str(EXTERNAL_HISTORY_FIELD.into()));
        assert!(!old.understands(ModelKind::IssueHistory, &history));
        assert!(!old.understands(ModelKind::ExternalLink, &Fields::new()));
        assert!(ClientSchema::CURRENT.understands(ModelKind::IssueHistory, &history));
        let mut github = Fields::new();
        github.insert("field".into(), Value::Str(GIT_HISTORY_FIELD.into()));
        assert!(old.understands(ModelKind::IssueHistory, &github));
    }

    #[test]
    fn a_legacy_peer_knows_every_older_model_and_no_reaction() {
        assert!(
            ModelKind::ALL
                .iter()
                .all(|k| ClientSchema::CURRENT.knows(*k))
        );
        assert!(ClientSchema::LEGACY.knows(ModelKind::TeamEstimate));
        assert!(!ClientSchema::LEGACY.knows(ModelKind::Reaction));
    }
}
