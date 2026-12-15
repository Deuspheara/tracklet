//! Starting a coding agent from an issue: the folder, the tool remembered, and the prompt written.
//! Nothing is opened (test runs are sandboxed).
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::boot;
use crate::app::RelKind;
use crate::services::agent::Tool;
use gpui::TestAppContext;
use model::richtext;

#[gpui::test]
fn the_shortcut_starts_the_agent_with_the_issue_in_the_team_folder(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (issue, other) = (fx.issues[0], fx.issues[1]);
    let folder = std::env::temp_dir().join(format!("tracklet-agent-repo-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let team = uuid::Uuid::from_u128(2);
    view.update(vcx, |t, cx| {
        t.set_agent_folder(team, folder.clone(), cx);
        t.settings.prefs.agents.instructions = "Run the tests first.".into();
        t.add_comment_body(issue, richtext::from_plain("Reproduced it"), None, cx);
        t.add_relation(issue, other, RelKind::Blocks, cx);
    });
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("cmd-alt-.");
    vcx.run_until_parked();
    let script = view.read_with(vcx, |t, _| t.agent_started.clone().expect("started"));
    assert!(
        script.ends_with("start-claude.command"),
        "the first tool by default"
    );
    let text = std::fs::read_to_string(&script).unwrap();
    assert!(
        text.contains(&folder.to_string_lossy().to_string()),
        "{text}"
    );
    let prompt = std::fs::read_to_string(script.with_file_name("prompt.md")).unwrap();
    for part in [
        "Work on ENG-1.",
        "# Issue 0",
        "Run the tests first.",
        "Reproduced it",
        "- Blocks ENG-2: Issue 1",
    ] {
        assert!(prompt.contains(part), "{part}\n{prompt}");
    }
    // Choosing the other tool makes it the one the shortcut starts.
    vcx.simulate_keystrokes("w o");
    vcx.run_until_parked();
    vcx.simulate_input("codex");
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        let started = t.agent_started.as_ref().expect("started");
        assert!(started.ends_with("start-codex.command"));
        assert_eq!(t.default_agent(), Some(Tool::Codex));
    });
    std::fs::remove_dir_all(folder).ok();
}

#[gpui::test]
fn a_team_without_a_folder_is_asked_for_one(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| t.open_detail(fx.issues[0], window, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("cmd-alt-.");
    vcx.run_until_parked();
    assert!(vcx.did_prompt_for_paths());
    view.read_with(vcx, |t, _| assert!(t.agent_started.is_none()));
}
