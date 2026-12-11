//! What teams carry beyond their rows: the icons a team can take, the order sub-teams stand in,
//! and what a sub-team inherits, in words.
//!
//! Owns: `TEAM_ICONS`, `teams_in_tree`, `inherited_names`, `INHERITABLE`.
//! Not allowed: rendering or mutation.
use super::TeamInfo;
use crate::i18n;
use model::*;

/// Icons a team can take instead of its initial.
pub const TEAM_ICONS: [&str; 12] = [
    "box",
    "code",
    "bot",
    "triangle-alert",
    "star",
    "target",
    "layers",
    "users",
    "file-text",
    "bell",
    "building-2",
    "chart-column",
];

/// What a sub-team can inherit: the bit and its name.
pub const INHERITABLE: [(i64, i18n::Msg); 4] = [
    (INHERIT_STATUSES, i18n::MAC_DATA_STATUSES),
    (INHERIT_LABELS, i18n::MAC_DATA_LABELS),
    (INHERIT_TEMPLATES, i18n::MAC_DATA_TEMPLATES),
    (INHERIT_CYCLES, i18n::MAC_DATA_CYCLES),
];

/// "statuses, labels and cycles".
pub fn inherited_names(inherits: i64) -> String {
    let names: Vec<String> = INHERITABLE
        .iter()
        .filter(|(bit, _)| inherits & bit != 0)
        .map(|(_, name)| i18n::t(*name).to_lowercase())
        .collect();
    match names.split_last() {
        None => i18n::t(i18n::MAC_DATA_NOTHING).into(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => {
            let said = i18n::t(i18n::MAC_DATA_AND_LAST);
            i18n::fill(&i18n::fill(said, "rest", rest.join(", ")), "last", last)
        }
    }
}

/// Teams in the order given, each followed by its sub-teams with their depth. A sub-team whose
/// parent is not among them (not one I am in) stands at the top.
pub fn teams_in_tree(teams: &[TeamInfo]) -> Vec<(usize, &TeamInfo)> {
    let listed = |t: &TeamInfo| t.parent.is_some_and(|p| teams.iter().any(|x| x.id == p));
    let mut out = vec![];
    for top in teams.iter().filter(|t| !listed(t)) {
        out.push((0, top));
        let under = teams.iter().filter(|t| t.parent == Some(top.id));
        out.extend(under.map(|t| (1, t)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn sub_teams_follow_their_parent() {
        let team = |n: u128, parent: Option<u128>| TeamInfo {
            id: Uuid::from_u128(n),
            name: n.to_string(),
            parent: parent.map(Uuid::from_u128),
            ..Default::default()
        };
        let teams = [
            team(1, Some(3)),
            team(2, None),
            team(3, None),
            team(4, Some(9)),
        ];
        let shown: Vec<(usize, &str)> = teams_in_tree(&teams)
            .into_iter()
            .map(|(d, t)| (d, t.name.as_str()))
            .collect();
        assert_eq!(shown, [(0, "2"), (0, "3"), (1, "1"), (0, "4")]);
    }

    #[test]
    fn every_team_icon_is_embedded() {
        use gpui::AssetSource as _;
        for name in TEAM_ICONS {
            let found = ui::Assets.load(&format!("icons/{name}.svg"));
            assert!(found.ok().flatten().is_some(), "{name}");
        }
    }

    #[test]
    fn inheritance_reads_as_a_phrase() {
        assert_eq!(inherited_names(0), "nothing");
        assert_eq!(inherited_names(INHERIT_CYCLES), "cycles");
        assert_eq!(
            inherited_names(INHERIT_STATUSES | INHERIT_LABELS | INHERIT_CYCLES),
            "statuses, labels and cycles"
        );
    }
}
