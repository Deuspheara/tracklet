//! Unit tests for the shortcut generation.
//! Covers: keycaps per platform, generation from the real keymap, user override, filter matching.
use super::rows_from_keymap::{DEFAULT_KEYMAP, chord_of, keycaps_of, shortcuts_from};
use super::*;

#[test]
fn keycaps_render_per_platform() {
    assert_eq!(keycaps_of("cmd-shift-z", true), ["⌘", "⇧", "Z"]);
    assert_eq!(keycaps_of("cmd-shift-z", false), ["Ctrl", "Shift", "Z"]);
    assert_eq!(keycaps_of("escape", true), ["Esc"]);
    assert_eq!(keycaps_of("?", true), ["?"]);
    assert_eq!(chord_of("g i", true), vec![vec!["G"], vec!["I"]]);
}

#[test]
fn generated_from_the_real_keymap() {
    let all = shortcuts_from(&[DEFAULT_KEYMAP], true);
    let find = |l: &str| all.iter().find(|s| s.label == l).cloned();
    let palette = find("Open command menu").expect("palette is bound");
    assert_eq!(palette.keys, vec![vec![vec!["⌘".to_string(), "K".into()]]]);
    let inbox = find("Go to inbox").expect("G I is bound");
    assert_eq!(inbox.keys[0].len(), 2, "a chord has two keystrokes");
    assert!(find("Keyboard shortcuts").is_some(), "? is bound");
    // Every binding in the file is covered: nothing is hidden behind the label table.
    assert!(all.iter().all(|s| !s.keys.is_empty()));
}

#[test]
fn user_override_replaces_default_keys() {
    let user = r#"[{"context":"IssueList","bindings":{"n":"tracklet::CreateIssue"}}]"#;
    let all = shortcuts_from(&[DEFAULT_KEYMAP, user], true);
    let c = all.iter().find(|s| s.label == "Create issue").unwrap();
    assert_eq!(c.keys, vec![vec![vec!["N".to_string()]]]);
}

#[test]
fn filter_matches_label_and_keycaps() {
    let all = shortcuts_from(&[DEFAULT_KEYMAP], true);
    let hits: Vec<_> = all.iter().filter(|s| matches(s, "inbox")).collect();
    assert!(hits.iter().any(|s| s.label == "Go to inbox"));
    assert!(
        all.iter()
            .filter(|s| matches(s, "k"))
            .any(|s| s.label == "Open command menu")
    );
}
