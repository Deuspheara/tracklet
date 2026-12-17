//! The single authorization module. Called by the mutation pipeline and by every read path.
//!
//! Groups: workspace (id = workspace id), team (id = team id), user (id = user id),
//! role (deterministic v5 id). A principal may read a row iff the row's groups intersect its own.
use model::*;
use uuid::Uuid;

/// One permission a token can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Read,
    Write,
    Comment,
    /// Subscribe to webhooks (`/api/v1/webhooks`).
    Webhooks,
}

impl Scope {
    /// Every scope, in the order they are written.
    pub const ALL: [Scope; 4] = [Scope::Read, Scope::Write, Scope::Comment, Scope::Webhooks];

    /// As stored and as asked for in OAuth.
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Write => "write",
            Scope::Comment => "comment",
            Scope::Webhooks => "webhooks",
        }
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// The set of scopes a token holds. `write` implies `read` and `comment`; `webhooks` implies
/// `read`. Unknown words are ignored, so stored text keeps its meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Scopes(u8);

impl Scopes {
    pub const FULL: Scopes = Scopes(0b0111);
    pub const READ_ONLY: Scopes = Scopes(0b0001);
    pub const NONE: Scopes = Scopes(0);

    pub fn parse(s: &str) -> Scopes {
        let mut out = Scopes::NONE;
        for word in s.split([' ', ',']) {
            if let Some(scope) = Scope::ALL.into_iter().find(|x| x.as_str() == word) {
                out = out.with(scope);
            }
        }
        out
    }

    /// This set with `scope` and what it implies.
    pub const fn with(self, scope: Scope) -> Scopes {
        let add = match scope {
            Scope::Read => 0b0001,
            Scope::Write => 0b0111,
            Scope::Comment => 0b0100,
            Scope::Webhooks => 0b1001,
        };
        Scopes(self.0 | add)
    }

    /// This set without `scope` (what it implied stays).
    pub fn without(self, scope: Scope) -> Scopes {
        Scopes(self.0 & !scope.bit())
    }

    pub fn has(self, scope: Scope) -> bool {
        self.0 & scope.bit() != 0
    }

    /// Every scope of this set is in `other`.
    pub fn within(self, other: Scopes) -> bool {
        self.0 & !other.0 == 0
    }

    /// The scopes in both.
    pub fn and(self, other: Scopes) -> Scopes {
        Scopes(self.0 & other.0)
    }

    /// Space separated, in a fixed order: what is stored.
    pub fn to_text(self) -> String {
        Scope::ALL
            .into_iter()
            .filter(|s| self.has(*s))
            .map(Scope::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Debug)]
pub struct Principal {
    pub user_id: Uuid,
    pub workspace_id: Uuid,
    pub groups: Vec<Uuid>,
    /// Workspace-level role; `None` = not a member.
    pub role: Option<i64>,
    pub scopes: Scopes,
    /// Internal callers (seeding, invitations) bypass permission checks.
    pub system: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
#[error("permission denied: {0}")]
pub struct Denied(pub String);

fn deny<T>(s: &str) -> Result<T, Denied> {
    Err(Denied(s.to_string()))
}

/// Groups of `user` derived from their membership rows.
pub fn groups_from_memberships(
    ws: Uuid,
    user: Uuid,
    memberships: &[Row],
) -> (Vec<Uuid>, Option<i64>) {
    let mut groups = vec![user];
    let mut role = None;
    for m in memberships
        .iter()
        .filter(|m| m.id_field("user_id") == Some(user))
    {
        match m.id_field("team_id") {
            None => {
                let r = m.int("role");
                role = Some(role.map_or(r, |x: i64| x.max(r)));
            }
            Some(t) => groups.push(t),
        }
    }
    if let Some(r) = role {
        groups.push(ws);
        groups.push(role_group(ws, r));
    }
    groups.sort();
    groups.dedup();
    (groups, role)
}

pub fn can_read(p: &Principal, row_groups: &[Uuid]) -> bool {
    p.scopes.has(Scope::Read) && (p.system || row_groups.iter().any(|g| p.groups.contains(g)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Insert,
    Update,
    Delete,
}

fn in_any(p: &Principal, groups: &[Uuid]) -> bool {
    groups.iter().any(|g| p.groups.contains(g))
}

/// Issues and what hangs off them: only members of their team change these.
fn is_team_work(model: ModelKind) -> bool {
    matches!(
        model,
        ModelKind::Issue
            | ModelKind::Comment
            | ModelKind::Attachment
            | ModelKind::IssueRelation
            | ModelKind::IssueMilestone
            | ModelKind::IssueTrash
            | ModelKind::IssueTriage
            | ModelKind::IssueDescriptionVersion
            | ModelKind::Document
    )
}

/// Check whether `p` may perform `kind` on `model`. `old`/`new` are the row before/after.
pub fn can_write(
    p: &Principal,
    kind: Kind,
    model: ModelKind,
    old: Option<&Row>,
    new: Option<&Row>,
    groups_old: &[Uuid],
    groups_new: &[Uuid],
) -> Result<(), Denied> {
    if p.system {
        return Ok(());
    }
    let Some(role) = p.role else {
        return deny("not a member of this workspace");
    };
    if !p.scopes.has(Scope::Read) {
        return deny("token lacks read scope");
    }
    // Reactions are commenting: a comment-scoped token (and a guest) may react.
    let is_comment = matches!(
        model,
        ModelKind::Comment
            | ModelKind::Reaction
            | ModelKind::DocumentComment
            | ModelKind::DocumentSubscription
            | ModelKind::IssueSubscription
            | ModelKind::UserAvatar
            | ModelKind::UserBlock
    );
    if is_comment {
        if !(p.scopes.has(Scope::Write) || p.scopes.has(Scope::Comment)) {
            return deny("token lacks comment scope");
        }
    } else if !p.scopes.has(Scope::Write) {
        return deny("token lacks write scope");
    }
    let admin = role >= ROLE_ADMIN;
    // Visibility: the actor must see both the old and the new location of the row.
    // Admins and owners manage every team of the workspace (reads remain group-filtered), but
    // do not change the work of a team they are not in. They may still create an issue there.
    let content = is_team_work(model);
    if (!admin || content) && kind != Kind::Insert && !in_any(p, groups_old) {
        return deny("row not visible to you");
    }
    let creates_issue = model == ModelKind::Issue && kind == Kind::Insert;
    if (!admin || (content && !creates_issue)) && kind != Kind::Delete && !in_any(p, groups_new) {
        return deny("cannot write into a group you do not belong to");
    }
    let member = role >= ROLE_MEMBER;
    let me = p.user_id;
    let owner_is_me = |r: Option<&Row>, f: &str| r.is_some_and(|r| r.id_field(f) == Some(me));
    match model {
        ModelKind::IssueHistory => deny("history is server-generated"),
        ModelKind::DocumentVersion => deny("versions are server-generated"),
        // Written by the server; an admin may take one out (text that should never have been
        // pasted, TRK-209).
        ModelKind::IssueDescriptionVersion => {
            if admin && kind == Kind::Delete {
                Ok(())
            } else {
                deny("versions are server-generated; only an admin may delete one")
            }
        }
        ModelKind::GitLink => deny("pull request links come from GitHub"),
        ModelKind::ExternalLink => deny("these links come from a connector"),
        // A member writes only their own branch and checkpoint. Any member clears a stale
        // branch; a checkpoint is its author's or an admin's to delete.
        ModelKind::IssueWorkspace | ModelKind::IssueCheckpoint => {
            let clears = kind == Kind::Delete
                && (model == ModelKind::IssueWorkspace || admin || owner_is_me(old, "user_id"));
            if !member {
                deny("guests are read-only (except comments)")
            } else if clears
                || (kind != Kind::Delete
                    && owner_is_me(new, "user_id")
                    && (kind == Kind::Insert || owner_is_me(old, "user_id")))
            {
                Ok(())
            } else {
                deny("you can only change your own")
            }
        }
        ModelKind::IssueActivity => deny("issue activity is server-generated"),
        ModelKind::Workspace => {
            if kind == Kind::Delete && role < ROLE_OWNER {
                deny("only the owner can delete the workspace")
            } else if admin {
                Ok(())
            } else {
                deny("admin only")
            }
        }
        ModelKind::Team | ModelKind::TeamProfile => {
            if admin {
                Ok(())
            } else {
                deny("admin only")
            }
        }
        ModelKind::Membership => {
            if !admin {
                return deny("admin only");
            }
            // Only owners may grant or touch the owner role.
            let touches_owner = [old, new]
                .iter()
                .flatten()
                .any(|r| r.int("role") >= ROLE_OWNER);
            if touches_owner && role < ROLE_OWNER {
                deny("only owners manage owners")
            } else {
                Ok(())
            }
        }
        // Members are added by invitation, and an account's address and kind are the
        // server's to set: sign-in and permissions rest on them.
        ModelKind::User => match kind {
            Kind::Insert => deny("members are added by invitation"),
            Kind::Update if old.is_some_and(|r| r.id == me) || admin => {
                let kept = |field: &str| {
                    old.and_then(|r| r.fields.get(field)) == new.and_then(|r| r.fields.get(field))
                };
                if kept("email") && kept("kind") {
                    Ok(())
                } else {
                    deny("email and account type cannot be changed")
                }
            }
            _ => deny("cannot modify other users"),
        },
        ModelKind::Notification => match kind {
            Kind::Insert => deny("notifications are server-generated"),
            _ if owner_is_me(old, "user_id") => Ok(()),
            _ => deny("not your notification"),
        },
        ModelKind::Comment => match kind {
            Kind::Insert => {
                if owner_is_me(new, "author_id") {
                    Ok(())
                } else {
                    deny("author must be the actor")
                }
            }
            _ => {
                if owner_is_me(old, "author_id") || admin {
                    Ok(())
                } else {
                    deny("only the author may edit")
                }
            }
        },
        ModelKind::DocumentComment => {
            // Anyone who writes may settle a thread; the words stay their author's.
            let only_resolves = old.zip(new).is_some_and(|(a, b)| {
                a.fields
                    .iter()
                    .all(|(k, v)| k == "resolved_at" || b.fields.get(k) == Some(v))
            });
            match kind {
                Kind::Insert if owner_is_me(new, "author_id") => Ok(()),
                Kind::Insert => deny("author must be the actor"),
                Kind::Update if only_resolves && member => Ok(()),
                _ if owner_is_me(old, "author_id") || admin => Ok(()),
                _ => deny("only the author may edit"),
            }
        }
        // Strictly personal: nobody, admins included, writes someone else's reaction.
        ModelKind::Reaction => match kind {
            Kind::Insert if owner_is_me(new, "user_id") => Ok(()),
            Kind::Delete if owner_is_me(old, "user_id") => Ok(()),
            Kind::Update => deny("reactions cannot be edited"),
            _ => deny("not your reaction"),
        },
        // A private view is strictly personal; admins may also manage the shared ones. Nobody
        // creates a view in someone else's name (it would land in their private group).
        ModelKind::View => match kind {
            Kind::Insert if owner_is_me(new, "owner_id") => Ok(()),
            Kind::Insert => deny("owner must be the actor"),
            _ if owner_is_me(old, "owner_id") => Ok(()),
            _ if admin && old.is_some_and(|r| r.get("shared") == Some(&Value::Bool(true))) => {
                Ok(())
            }
            _ => deny("not your view"),
        },
        ModelKind::ProjectUpdate | ModelKind::InitiativeUpdate => {
            if !member {
                return deny("guests are read-only (except comments)");
            }
            if kind == Kind::Insert {
                if owner_is_me(new, "author_id") {
                    Ok(())
                } else {
                    deny("author must be the actor")
                }
            } else if owner_is_me(old, "author_id") || admin {
                Ok(())
            } else {
                deny("only the author may edit")
            }
        }
        ModelKind::NotificationState
        | ModelKind::Reminder
        | ModelKind::EmailPrefs
        | ModelKind::DocumentSubscription
        | ModelKind::IssueSubscription
        | ModelKind::UserAvatar
        | ModelKind::UserBlock
        | ModelKind::SavedDraft
        | ModelKind::Favorite => {
            let mine = if kind == Kind::Insert {
                owner_is_me(new, "user_id")
            } else {
                owner_is_me(old, "user_id")
            };
            if mine {
                Ok(())
            } else {
                deny("not your notification")
            }
        }
        ModelKind::CycleRule
        | ModelKind::TeamEstimate
        | ModelKind::TeamAutomation
        | ModelKind::TeamTriage
        | ModelKind::TeamDisplay
        | ModelKind::CycleAutoAdd => {
            if admin {
                Ok(())
            } else {
                deny("admin only")
            }
        }
        ModelKind::Attachment if kind == Kind::Insert && !owner_is_me(new, "creator_id") => {
            deny("creator must be the actor")
        }
        ModelKind::Issue
        | ModelKind::RecurringIssue
        | ModelKind::Document
        | ModelKind::Dashboard
            if kind == Kind::Insert && !owner_is_me(new, "creator_id") =>
        {
            deny("creator must be the actor")
        }
        ModelKind::Label
            if new.or(old).is_some_and(|r| r.id_field("team_id").is_none()) && !member =>
        {
            deny("members only")
        }
        _ => {
            if member {
                Ok(())
            } else {
                deny("guests are read-only (except comments)")
            }
        }
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn scopes_keep_what_stored_text_meant() {
        let full = Scopes::parse("read write comment");
        assert_eq!(full, Scopes::FULL);
        assert_eq!(Scopes::parse("write"), Scopes::FULL);
        assert_eq!(Scopes::parse("read"), Scopes::READ_ONLY);
        let c = Scopes::parse("comment");
        assert!(c.has(Scope::Comment) && !c.has(Scope::Read) && !c.has(Scope::Write));
        assert_eq!(Scopes::parse("nonsense"), Scopes::NONE);
        let w = Scopes::parse("webhooks");
        assert!(w.has(Scope::Webhooks) && w.has(Scope::Read) && !w.has(Scope::Write));
        assert!(!Scopes::FULL.has(Scope::Webhooks));
        assert_eq!(Scopes::parse("read,write").to_text(), "read write comment");
        assert_eq!(Scopes::parse(&w.to_text()), w);
        assert!(Scopes::READ_ONLY.within(Scopes::FULL));
        assert!(!w.within(Scopes::FULL));
    }
}
