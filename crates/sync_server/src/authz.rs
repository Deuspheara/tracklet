//! The single authorization module. Called by the mutation pipeline and by every read path.
//!
//! Groups: workspace (id = workspace id), team (id = team id), user (id = user id),
//! role (deterministic v5 id). A principal may read a row iff the row's groups intersect its own.
use model::*;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scopes {
    pub read: bool,
    pub write: bool,
    pub comment: bool,
}
impl Scopes {
    pub const FULL: Scopes = Scopes {
        read: true,
        write: true,
        comment: true,
    };
    pub const READ_ONLY: Scopes = Scopes {
        read: true,
        write: false,
        comment: false,
    };
    pub fn parse(s: &str) -> Scopes {
        let has = |x: &str| s.split([' ', ',']).any(|p| p == x);
        Scopes {
            read: has("read") || has("write"),
            write: has("write"),
            comment: has("comment") || has("write"),
        }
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
    p.scopes.read && (p.system || row_groups.iter().any(|g| p.groups.contains(g)))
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
    if !p.scopes.read {
        return deny("token lacks read scope");
    }
    // Reactions are commenting: a comment-scoped token (and a guest) may react.
    let is_comment = matches!(
        model,
        ModelKind::Comment
            | ModelKind::Reaction
            | ModelKind::DocumentComment
            | ModelKind::DocumentSubscription
    );
    if is_comment {
        if !(p.scopes.write || p.scopes.comment) {
            return deny("token lacks comment scope");
        }
    } else if !p.scopes.write {
        return deny("token lacks write scope");
    }
    let admin = role >= ROLE_ADMIN;
    // Visibility: the actor must see both the old and the new location of the row.
    // Admins and owners manage every team of the workspace (reads remain group-filtered).
    if !admin && kind != Kind::Insert && !in_any(p, groups_old) {
        return deny("row not visible to you");
    }
    if !admin && kind != Kind::Delete && !in_any(p, groups_new) {
        return deny("cannot write into a group you do not belong to");
    }
    let member = role >= ROLE_MEMBER;
    let me = p.user_id;
    let owner_is_me = |r: Option<&Row>, f: &str| r.is_some_and(|r| r.id_field(f) == Some(me));
    match model {
        ModelKind::IssueHistory => deny("history is server-generated"),
        ModelKind::DocumentVersion => deny("versions are server-generated"),
        ModelKind::GitLink => deny("pull request links come from GitHub"),
        ModelKind::IssueActivity => deny("issue activity is server-generated"),
        ModelKind::Workspace => {
            if admin {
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
        ModelKind::User => match kind {
            Kind::Update if old.is_some_and(|r| r.id == me) || admin => Ok(()),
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
