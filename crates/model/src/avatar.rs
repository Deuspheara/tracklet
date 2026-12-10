//! How a person and a project look (TRK-270): the companions and symbols a person may pick, and
//! what shows when nobody picked.
//!
//! Owns: `CHARACTERS`, `FACES`, `PROJECT_ICONS`, `default_avatar`, `default_project_icon`. The
//! colour is not here: it stays `User.color` and `Project.color`.
//! Invariant: an id is only ever added at the end of a list, and the server learns it before any
//! client offers it. The defaults are part of the contract: web and mobile read the server's
//! answer, the desktop calls these, and all must agree.
//! Not allowed: drawings (each app draws its own), IO.
use uuid::Uuid;

/// The characters of a person's avatar, in the order of the picker.
pub const CHARACTERS: [&str; 6] = ["cat", "blob", "peach", "sprout", "robot", "ghost"];
/// The faces they may wear, in the order of the picker.
pub const FACES: [&str; 6] = ["wink", "smile", "happy", "owl", "visor", "wow"];
/// A project's symbols (Phosphor Icons names), in the order of the picker.
pub const PROJECT_ICONS: [&str; 12] = [
    "device-mobile",
    "bug",
    "rocket-launch",
    "globe",
    "palette",
    "hard-drives",
    "lightbulb",
    "image",
    "lock",
    "chat-circle",
    "megaphone",
    "star",
];

/// The character that an agent always wears until one is chosen.
pub const AGENT_CHARACTER: &str = "robot";

/// The last four bytes of an id, as a number: what every default is cut from. Not the first
/// ones: ids are UUIDv7, which open with the time, so things made together would look alike.
fn seed(id: Uuid) -> u32 {
    let b = id.as_bytes();
    u32::from_be_bytes([b[12], b[13], b[14], b[15]])
}

/// The character and face a person wears when they chose none. `agent` is whether the account
/// is an agent's.
pub fn default_avatar(user: Uuid, agent: bool) -> (&'static str, &'static str) {
    let n = seed(user) as usize;
    let character = if agent {
        AGENT_CHARACTER
    } else {
        CHARACTERS[n % CHARACTERS.len()]
    };
    (character, FACES[(n / CHARACTERS.len()) % FACES.len()])
}

/// The symbol a project shows when none was chosen.
pub fn default_project_icon(project: Uuid) -> &'static str {
    PROJECT_ICONS[seed(project) as usize % PROJECT_ICONS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_cut_from_the_last_four_bytes() {
        // 0x00000000 and 0x0000000d (13): 13 mod 6 = 1, (13 div 6) mod 6 = 2; 13 mod 12 = 1.
        let zero = Uuid::from_u128(0);
        let thirteen = Uuid::from_u128(13);
        assert_eq!(default_avatar(zero, false), ("cat", "wink"));
        assert_eq!(default_avatar(thirteen, false), ("blob", "happy"));
        assert_eq!(default_avatar(thirteen, true), ("robot", "happy"));
        assert_eq!(default_project_icon(zero), "device-mobile");
        assert_eq!(default_project_icon(thirteen), "bug");
    }

    #[test]
    fn ids_made_together_do_not_look_alike() {
        // Two UUIDv7 of the same millisecond: same first bytes, different random ends.
        let a = Uuid::from_u128(0x01a2_61bf_b463_7644_acd1_85a8_0000_0000);
        let b = Uuid::from_u128(0x01a2_61bf_b463_7a10_9f02_11c3_0000_000d);
        assert_ne!(default_avatar(a, false), default_avatar(b, false));
        assert_ne!(default_project_icon(a), default_project_icon(b));
    }

    #[test]
    fn every_default_is_on_the_lists() {
        for i in 0..500u128 {
            let id = Uuid::from_u128(i.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let (c, f) = default_avatar(id, false);
            assert!(CHARACTERS.contains(&c) && FACES.contains(&f));
            assert!(PROJECT_ICONS.contains(&default_project_icon(id)));
        }
    }
}
