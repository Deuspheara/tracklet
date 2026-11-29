//! Scenes `settings-*`: members, labels and their roles.
//!
//! Owns: `settings_rows` (memberships and roles; also applied to non-settings scenes).
use super::builders::*;
use model::Entity as _;
use model::*;
use uuid::Uuid;

/// Settings screens: workspace memberships (roles), join dates and, for the `settings-*` Studio
/// fixtures, the data of the reference screenshots (one admin, a labelled group).
pub(super) fn settings_rows(rows: &mut Vec<Row>, name: &str, ws: Uuid, users: &[Uuid], me: Uuid) {
    use ModelKind as M;
    let studio_settings = name.starts_with("settings-");
    let joined = FIXED_NOW_MS - 330 * DAY;
    if studio_settings {
        set(rows, M::Workspace, ws, "created_at", Value::Int(joined));
        set(rows, M::User, me, "name", Value::Str("Robin Sato".into()));
        set(
            rows,
            M::User,
            me,
            "email",
            Value::Str("robin.sato@example.com".into()),
        );
    }
    for u in users {
        set(rows, M::User, *u, "created_at", Value::Int(joined));
        if studio_settings && *u != me {
            continue;
        }
        let mid = id(5000 + u.as_u128());
        let role = if *u == me { ROLE_ADMIN } else { ROLE_MEMBER };
        let mut r = Row::new(
            M::Membership,
            mid,
            Membership {
                id: mid,
                user_id: *u,
                team_id: None,
                role,
            }
            .to_fields(),
        );
        r.groups = vec![ws];
        rows.push(r);
    }
    if studio_settings {
        // A group of labels created a day after the workspace (v7-style ids carry the creation time).
        let created = (FIXED_NOW_MS - 329 * DAY) as u128;
        for (i, (n, c)) in [
            ("Blocked", "#4cb782"),
            ("In QA", "#95a2b3"),
            ("Ready for Dev", "#d4a49a"),
            ("Needs Spec", "#f2994a"),
        ]
        .iter()
        .enumerate()
        {
            let lid =
                Uuid::from_u128((created << 80) | (0x7 << 76) | (0x8 << 62) | (i as u128 + 1));
            let mut r = Row::new(
                M::Label,
                lid,
                Label {
                    id: lid,
                    team_id: None,
                    name: format!("Workflow Tags/{n}"),
                    color: (*c).into(),
                }
                .to_fields(),
            );
            r.groups = vec![ws];
            rows.push(r);
        }
    }
}
