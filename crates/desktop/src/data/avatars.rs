//! How people and projects look (TRK-270): what a row chose, else the shared default.
//!
//! Owns: `avatar_of`, `icon_of`, `publish_looks`, `avatar_op`, `icon_op`, `pick_at_random`,
//! `AVATAR_COLORS`. The lists and the defaults are in `model` (they are a contract with the server).
//! Entry points: `Lookup::build` (reads), the profile page and project dialog (writes).
//! Not allowed: drawing (that is `ui::avatar`).
use super::UserInfo;
use model::{
    CHARACTERS, Entity, FACES, ModelKind, PROJECT_ICONS, ProjectIcon, UserAvatar, default_avatar,
    default_project_icon, project_icon_id, user_avatar_id,
};
use protocol::Op;
use std::collections::HashMap;
use sync_client::ClientCore;
use uuid::Uuid;

/// The entry of `list` that is `v`, as a static string.
fn on_list(list: &'static [&'static str], v: &str) -> Option<&'static str> {
    list.iter().copied().find(|x| *x == v)
}

/// The character and face of a person: their row, else the default. A value this build does not
/// know (a newer build wrote it) counts as the default.
pub fn avatar_of(core: &ClientCore, user: Uuid, agent: bool) -> (&'static str, &'static str) {
    let (dc, df) = default_avatar(user, agent);
    let Some(row) = core.pool.get(ModelKind::UserAvatar, user_avatar_id(user)) else {
        return (dc, df);
    };
    (
        on_list(&CHARACTERS, row.str("character")).unwrap_or(dc),
        on_list(&FACES, row.str("face")).unwrap_or(df),
    )
}

/// The symbol of a project: its row, else the default.
pub fn icon_of(core: &ClientCore, project: Uuid) -> &'static str {
    core.pool
        .get(ModelKind::ProjectIcon, project_icon_id(project))
        .and_then(|r| on_list(&PROJECT_ICONS, r.str("icon")))
        .unwrap_or_else(|| default_project_icon(project))
}

/// Gives `ui::avatar` what it needs to draw each person by name.
pub fn publish_looks(users: &HashMap<Uuid, UserInfo>) {
    ui::set_looks(
        users
            .values()
            .map(|u| {
                (
                    u.name.clone(),
                    ui::Look {
                        character: u.character.into(),
                        face: u.face.into(),
                        hue: u.color.h,
                    },
                )
            })
            .collect(),
    );
}

/// Colours offered for a person (hex), left to right, as in the picker of the mockup.
pub const AVATAR_COLORS: [u32; 9] = [
    0x4a8fe6, 0x5f64d5, 0xbf5fe0, 0xe0539a, 0xe8763a, 0xe8b73a, 0x78d64a, 0x3ad6a8, 0x3ab5e8,
];

/// The write that makes `user` wear `character` and `face`: a new row, or the row changed.
pub fn avatar_op(exists: bool, user: Uuid, character: &str, face: &str) -> Op {
    let id = user_avatar_id(user);
    let model = ModelKind::UserAvatar;
    let mut fields = UserAvatar {
        id,
        user_id: user,
        character: character.into(),
        face: face.into(),
    }
    .to_fields();
    if exists {
        fields.retain(|name, _| name == "character" || name == "face");
        Op::Update { model, id, fields }
    } else {
        Op::Insert { model, id, fields }
    }
}

/// The write that gives `project` the symbol `icon`.
pub fn icon_op(exists: bool, project: Uuid, icon: &str) -> Op {
    let id = project_icon_id(project);
    let model = ModelKind::ProjectIcon;
    let mut fields = ProjectIcon {
        id,
        project_id: project,
        icon: icon.into(),
    }
    .to_fields();
    if exists {
        fields.retain(|name, _| name == "icon");
        Op::Update { model, id, fields }
    } else {
        Op::Insert { model, id, fields }
    }
}

/// A character and face chosen by chance ("Random" in the picker); `seed` is any number.
pub fn pick_at_random(seed: u128) -> (&'static str, &'static str) {
    let n = (seed >> 8) as usize;
    (
        CHARACTERS[n % CHARACTERS.len()],
        FACES[(n / CHARACTERS.len()) % FACES.len()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_random_pick_is_on_the_lists() {
        for s in 0..200u128 {
            let (c, f) = pick_at_random(s.wrapping_mul(0x9e37_79b9_7f4a_7c15) << 7);
            assert!(CHARACTERS.contains(&c) && FACES.contains(&f));
        }
    }

    #[test]
    fn writes_name_only_what_changes() {
        let u = Uuid::from_u128(5);
        let Op::Update { fields, .. } = avatar_op(true, u, "cat", "owl") else {
            panic!("an existing row is updated");
        };
        assert_eq!(fields.len(), 2);
        assert!(matches!(
            avatar_op(false, u, "cat", "owl"),
            Op::Insert { .. }
        ));
        let Op::Update { fields, .. } = icon_op(true, u, "bug") else {
            panic!("an existing row is updated");
        };
        assert_eq!(fields.len(), 1);
    }
}
