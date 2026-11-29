//! Issue templates with real clicks and keys: writing one in Settings, creating from it in the
//! create modal, with ⌥C and from the command palette, editing and deleting it.
use super::*;
use crate::data::SettingsPage;
use gpui::{Modifiers, Pixels, Point};
use ui::TextInput;

const TEAM: Uuid = Uuid::from_u128(2);

/// Click the middle of the element probed as `key`.
fn click(key: &str, vcx: &mut VisualTestContext) {
    ui::force_probes();
    // A closing dialog keeps an input shield for its exit animation.
    ui::motion::force_reduce_motion();
    // Probe bounds are recorded while painting: draw again before aiming.
    draw(vcx);
    let at: Point<Pixels> = vcx
        .update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("no element {key}"))
        .center();
    vcx.simulate_click(at, Modifiers::default());
    // Whatever the click opened anchors and takes focus on the following frames.
    draw(vcx);
}

fn draw(vcx: &mut VisualTestContext) {
    for _ in 0..3 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
}

fn templates(fx: &Fixture) -> Vec<IssueTemplate> {
    let mut v: Vec<IssueTemplate> = fx.sync.read(|c| {
        c.pool
            .all(ModelKind::IssueTemplate)
            .filter_map(Row::to_entity)
            .collect()
    });
    v.sort_by_key(|t| t.name.clone());
    v
}

fn issue(fx: &Fixture, title: &str) -> Option<Issue> {
    fx.sync.read(|c| {
        c.pool
            .all(ModelKind::Issue)
            .filter_map(Row::to_entity)
            .find(|i: &Issue| i.title == title)
    })
}

/// The text of the create draft's focused field, by name.
fn focused(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> &'static str {
    vcx.update(|window, cx| {
        let c = view.read(cx).create.as_ref().expect("modal open");
        let is =
            |i: &gpui::Entity<TextInput>| gpui::Focusable::focus_handle(i, cx).is_focused(window);
        match () {
            _ if c.template.as_ref().is_some_and(|t| is(&t.name)) => "name",
            _ if is(&c.title) => "title",
            _ if is(&c.desc) => "description",
            _ if is(&c.sub_issues) => "sub-issues",
            _ => "none",
        }
    })
}

fn add_template(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext, name: &str) -> Uuid {
    let id = Uuid::new_v5(&NS, name.as_bytes());
    let t = IssueTemplate {
        id,
        team_id: Some(TEAM),
        name: name.into(),
        title: format!("{name}: "),
        description: "Steps to reproduce".into(),
        priority: 2,
        state_id: Some(Uuid::from_u128(102)),
        assignee_id: Some(Uuid::from_u128(3)),
        label_ids: vec![],
        project_id: None,
        estimate: Some(3),
        sub_issues: "Reproduce\nWrite a test".into(),
        created_at: 0,
    };
    view.update(vcx, |view, cx| {
        view.mutate(
            vec![protocol::Op::Insert {
                model: ModelKind::IssueTemplate,
                id,
                fields: t.to_fields(),
            }],
            cx,
        )
    });
    vcx.run_until_parked();
    id
}

#[gpui::test]
fn a_template_is_written_in_settings_with_keys_and_clicks(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, w, cx| {
        t.open_settings_page(SettingsPage::Templates, w, cx)
    });
    click("template-new", vcx);
    assert_eq!(focused(&view, vcx), "name");
    vcx.simulate_input("Bug report");
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(&view, vcx), "title");
    vcx.simulate_input("Bug: ");
    vcx.simulate_keystrokes("tab");
    vcx.simulate_input("What happened?");
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(&view, vcx), "sub-issues");
    vcx.simulate_input("Reproduce");
    vcx.simulate_keystrokes("enter");
    vcx.simulate_input("Fix");
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(&view, vcx), "name", "Tab wraps");
    vcx.simulate_keystrokes("shift-tab");
    assert_eq!(focused(&view, vcx), "sub-issues");
    assert!(templates(&fx).is_empty(), "nothing saved yet");
    // the new template belongs to the workspace until a team is chosen
    click("chip-scope", vcx);
    vcx.simulate_input("eng");
    vcx.simulate_keystrokes("enter");
    click("chip-priority", vcx);
    vcx.simulate_input("urgent");
    vcx.simulate_keystrokes("enter");
    click("chip-status", vcx);
    vcx.simulate_input("progress");
    vcx.simulate_keystrokes("enter");
    click("create-submit", vcx);
    let saved = templates(&fx);
    assert_eq!(saved.len(), 1);
    let t = &saved[0];
    assert_eq!(
        (t.name.as_str(), t.title.as_str(), t.team_id, t.priority),
        ("Bug report", "Bug:", Some(TEAM), 1)
    );
    assert_eq!(t.description, "What happened?");
    assert_eq!(t.sub_issues, "Reproduce\nFix");
    assert_eq!(t.state_id, Some(fx.states[2]));
    assert!(fx.sync.status().pending >= 1);
    view.read_with(vcx, |t, _| {
        assert!(t.create.is_none() && t.overlay == Overlay::None);
        assert_eq!(t.view, View::Settings(SettingsPage::Templates));
    });
    assert!(issue(&fx, "Bug:").is_none(), "no issue was created");

    // edit it from its row; an empty name is refused and keeps the editor open
    click("template-row-0", vcx);
    vcx.simulate_keystrokes("cmd-a backspace cmd-enter");
    view.read_with(vcx, |t, _| assert!(t.create.is_some()));
    assert_eq!(templates(&fx)[0].name, "Bug report");
    vcx.simulate_input("Defect");
    vcx.simulate_keystrokes("cmd-enter");
    assert_eq!(templates(&fx)[0].name, "Defect");
    assert_eq!(templates(&fx)[0].sub_issues, "Reproduce\nFix");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(templates(&fx)[0].name, "Bug report", "one undo step");

    // the row menu duplicates and deletes, and the delete can be undone
    click("template-more-0", vcx);
    vcx.simulate_keystrokes("down enter");
    assert_eq!(templates(&fx).len(), 2);
    assert_eq!(templates(&fx)[1].name, "Bug report copy");
    click("template-more-0", vcx);
    vcx.simulate_keystrokes("end enter");
    assert_eq!(templates(&fx).len(), 1);
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(templates(&fx).len(), 2);
}

#[gpui::test]
fn the_create_modal_fills_from_a_template_and_creates_its_sub_issues(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = add_template(&view, vcx, "Bug");
    vcx.simulate_keystrokes("c");
    click("chip-template", vcx);
    vcx.simulate_keystrokes("down enter");
    let draft = |vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, cx| {
            let c = t.create.as_ref().unwrap();
            (
                c.applied.as_ref().map(|a| a.id),
                c.title.read(cx).text().to_string(),
                c.priority,
                c.state,
                c.estimate,
                c.sub_issues.read(cx).text().to_string(),
            )
        })
    };
    let filled = (
        Some(id),
        "Bug: ".to_string(),
        2,
        Some(fx.states[2]),
        Some(3),
        "Reproduce\nWrite a test".to_string(),
    );
    assert_eq!(draft(vcx), filled);
    assert_eq!(focused(&view, vcx), "title", "back to typing");
    // taking it off from the keyboard empties what it filled in, not what I typed
    vcx.simulate_input("crash on start");
    vcx.simulate_keystrokes("cmd-shift-t");
    view.read_with(vcx, |t, _| assert!(t.picker.is_some()));
    vcx.simulate_input("no template");
    vcx.simulate_keystrokes("enter");
    assert_eq!(
        draft(vcx),
        (
            None,
            "Bug: crash on start".to_string(),
            0,
            None,
            None,
            String::new()
        )
    );
    vcx.simulate_keystrokes("cmd-shift-t down enter");
    assert_eq!(draft(vcx).1, "Bug: crash on start", "typed text is kept");
    vcx.simulate_keystrokes("enter");
    let parent = issue(&fx, "Bug: crash on start").expect("created");
    assert_eq!(
        (parent.priority, parent.state_id, parent.assignee_id),
        (2, fx.states[2], Some(fx.me))
    );
    assert_eq!(
        richtext::to_plain(&parent.description.0),
        "Steps to reproduce"
    );
    let mut subs: Vec<Issue> = fx.sync.read(|c| {
        c.pool
            .by_index(ModelKind::Issue, "parent_id", parent.id)
            .filter_map(Row::to_entity)
            .collect()
    });
    subs.sort_by_key(|i| i.sort_key.clone());
    let titles: Vec<_> = subs.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, ["Reproduce", "Write a test"]);
    vcx.simulate_keystrokes("cmd-z");
    assert!(
        issue(&fx, "Bug: crash on start").is_none() && issue(&fx, "Reproduce").is_none(),
        "one undo removes the issue and its sub-issues"
    );
}

#[gpui::test]
fn templates_are_reachable_from_the_keyboard_everywhere(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    // nothing to pick from yet
    vcx.simulate_keystrokes("alt-c");
    view.read_with(vcx, |t, _| {
        assert!(t.picker.is_none() && t.create.is_none())
    });
    let id = add_template(&view, vcx, "Release");
    let applied = |vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| {
            t.create
                .as_ref()
                .and_then(|c| c.applied.as_ref())
                .map(|a| a.id)
        })
    };
    vcx.simulate_keystrokes("alt-c");
    view.read_with(vcx, |t, _| {
        assert!(t.picker.as_ref().is_some_and(|p| p.in_palette))
    });
    vcx.simulate_keystrokes("enter");
    assert_eq!(applied(vcx), Some(id));
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| {
        assert!(t.create.is_none() || t.overlay == Overlay::None)
    });
    // by name in the command palette
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("template release");
    vcx.simulate_keystrokes("enter");
    assert_eq!(applied(vcx), Some(id));
    vcx.simulate_keystrokes("escape");
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("new issue template");
    vcx.simulate_keystrokes("enter");
    view.read_with(vcx, |t, _| {
        let editor = t.create.as_ref().and_then(|c| c.template.as_ref());
        assert!(editor.is_some_and(|e| e.id.is_none()));
    });
}
