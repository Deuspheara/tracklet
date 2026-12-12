//! Who may do what: the server's role and token-scope questions, in one place.
//!
//! Owns: the server's role questions and token-scope refusals.
//! Must not: load anything (callers pass the role read at this call), or decide which rows a
//! person sees or writes: that is `sync_server::authz`, which the sync engine enforces.
use crate::error::{ApiError, ApiResult};
use model::{ROLE_ADMIN, ROLE_GUEST, ROLE_MEMBER, ROLE_OWNER};
use sync_server::{Scope, Scopes};
use uuid::Uuid;

/// In the workspace, in any role. `None` is someone who is not.
pub fn is_member(role: Option<i64>) -> bool {
    role.is_some()
}

/// A member or above: not a guest.
pub fn is_full_member(role: impl Into<Option<i64>>) -> bool {
    role.into().is_some_and(|r| r >= ROLE_MEMBER)
}

/// An admin or the owner.
pub fn is_admin(role: impl Into<Option<i64>>) -> bool {
    role.into().is_some_and(|r| r >= ROLE_ADMIN)
}

pub fn is_owner(role: impl Into<Option<i64>>) -> bool {
    role.into().is_some_and(|r| r >= ROLE_OWNER)
}

/// The roles an invitation can give: nobody is invited as owner.
pub fn can_be_invited_as(role: i64) -> bool {
    (ROLE_GUEST..=ROLE_ADMIN).contains(&role)
}

/// Whether `by` may decide or undo what an agent does for `requester`: that person while they
/// are still a member, or an admin.
pub fn can_decide_for(by: Uuid, role: Option<i64>, requester: Uuid) -> bool {
    is_member(role) && (by == requester || is_admin(role))
}

/// Refuses a token without `scope`, in the words of the address that asks.
pub fn require_scope(scopes: Scopes, scope: Scope, refusal: &str) -> ApiResult<()> {
    if !scopes.has(scope) {
        return Err(ApiError::forbidden(refusal));
    }
    Ok(())
}

/// Refuses anyone but an admin whose token carries `scope`.
pub fn require_admin(role: Option<i64>, scopes: Scopes, scope: Scope) -> ApiResult<()> {
    if !is_admin(role) || !scopes.has(scope) {
        return Err(ApiError::forbidden("admins only"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLES: [Option<i64>; 5] = [
        None,
        Some(ROLE_GUEST),
        Some(ROLE_MEMBER),
        Some(ROLE_ADMIN),
        Some(ROLE_OWNER),
    ];

    fn who(question: impl Fn(Option<i64>) -> bool) -> [bool; 5] {
        ROLES.map(question)
    }

    #[test]
    fn each_question_admits_the_roles_it_names() {
        assert_eq!(who(is_member), [false, true, true, true, true]);
        assert_eq!(who(is_full_member), [false, false, true, true, true]);
        assert_eq!(who(is_admin), [false, false, false, true, true]);
        assert_eq!(who(is_owner), [false, false, false, false, true]);
        let invited = [ROLE_GUEST, ROLE_MEMBER, ROLE_ADMIN, ROLE_OWNER].map(can_be_invited_as);
        assert_eq!(invited, [true, true, true, false]);
    }

    #[test]
    fn an_agents_work_is_decided_by_its_requester_or_an_admin() {
        let (me, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let own = |role| can_decide_for(me, role, me);
        assert_eq!(who(own), [false, true, true, true, true]);
        let others = |role| can_decide_for(me, role, other);
        assert_eq!(who(others), [false, false, false, true, true]);
    }

    #[test]
    fn an_admin_also_needs_the_scope() {
        let admits = |role, scopes| require_admin(role, scopes, Scope::Write).is_ok();
        assert!(admits(Some(ROLE_ADMIN), Scopes::FULL));
        assert!(!admits(Some(ROLE_ADMIN), Scopes::READ_ONLY));
        assert!(!admits(Some(ROLE_MEMBER), Scopes::FULL));
        assert!(require_scope(Scopes::NONE, Scope::Read, "no").is_err());
    }
}
