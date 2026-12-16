//! Controls built on the foundation, on real screens: each one that shows has a name for
//! assistive technology, the switches of a page report and change their setting, and dialogs are
//! announced by name, keep the keyboard inside and close on Escape.
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::go;
use crate::app::Tracklet;
use crate::data::{SettingsPage, View};
use crate::screens::settings::{Confirm, Dialog};
use gpui::{Context, Entity, Modifiers, TestAppContext, VisualTestContext, Window};
use ui::a11y::{ElementSnapshot, Role, controls, named};

/// `role bounds` of the visible controls that have no name.
fn unnamed(vcx: &mut VisualTestContext) -> Vec<String> {
    vcx.update(|window, _| {
        controls(window)
            .iter()
            .filter(|c| c.label().is_none_or(str::is_empty))
            .map(|c| format!("{:?} {:?}", c.role().unwrap(), c.path()))
            .collect()
    })
}

fn pages(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<View> {
    view.read_with(vcx, |t, _| {
        let team = t.lookup.teams[0].id;
        let mut pages = vec![
            View::Inbox,
            View::MyIssues,
            View::Team(team),
            View::Board(team),
            View::Projects,
            View::Cycles,
            View::Views,
            View::Initiatives,
        ];
        pages.extend(t.lookup.projects.first().map(|p| View::Project(p.id)));
        pages.extend(t.lookup.cycles.first().map(|c| View::Cycle(c.id)));
        for page in [
            SettingsPage::Preferences,
            SettingsPage::Notifications,
            SettingsPage::Subscription,
            SettingsPage::Labels,
            SettingsPage::Teams,
            SettingsPage::Members,
            SettingsPage::Tokens,
            SettingsPage::Connect,
            SettingsPage::AgentActions,
            SettingsPage::Connections,
            SettingsPage::Github,
            SettingsPage::Webhooks,
            SettingsPage::ConnectedApps,
        ] {
            pages.push(View::Settings(page));
        }
        pages
    })
}

#[gpui::test]
fn every_control_on_the_main_screens_has_a_name(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let mut missing = vec![];
    let mut seen = 0;
    for page in pages(&view, vcx) {
        go(&view, vcx, page.clone());
        seen += vcx.update(|window, _| controls(window).len());
        missing.extend(unnamed(vcx).into_iter().map(|m| format!("{page:?}: {m}")));
    }
    let team = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    go(&view, vcx, View::Team(team));
    let issue = view.read_with(vcx, |t, _| *t.query.ids().first().expect("an issue"));
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    settle(&view, vcx, false);
    seen += vcx.update(|window, _| controls(window).len());
    missing.extend(unnamed(vcx).into_iter().map(|m| format!("issue: {m}")));
    assert!(seen > 40, "only {seen} controls were observed");
    assert!(
        missing.is_empty(),
        "controls without a name:\n{}",
        missing.join("\n")
    );
}

#[gpui::test]
fn a_notification_switch_reports_and_changes_its_setting(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Settings(SettingsPage::Notifications));
    let read = |vcx: &mut VisualTestContext| {
        vcx.update(|window, _| {
            let s = named(window, "Mentions");
            (s.role(), s.checked(), s.bounds().center())
        })
    };
    let (role, was, at) = read(vcx);
    assert_eq!(role, Some(Role::Switch));
    vcx.simulate_click(at, Modifiers::default());
    settle(&view, vcx, false);
    assert_eq!(read(vcx).1, was.map(|on| !on), "one click, one change");
}

/// The dialogs that show, as assistive technology sees them.
fn dialogs(vcx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    vcx.update(|window, _| {
        controls(window)
            .into_iter()
            .filter(|c| matches!(c.role(), Some(Role::Dialog | Role::AlertDialog)))
            .collect()
    })
}

type Open = fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>);

#[gpui::test]
fn every_dialog_is_named_keeps_tab_inside_and_closes_on_escape(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let cases: [(View, Open, Role, &str); 5] = [
        (
            View::Settings(SettingsPage::Labels),
            |t, w, cx| t.open_label_dialog(None, None, w, cx),
            Role::Dialog,
            "New label",
        ),
        (
            View::Settings(SettingsPage::Teams),
            |t, w, cx| {
                let team = t.lookup.teams[0].id;
                t.open_state_dialog(team, None, w, cx)
            },
            Role::Dialog,
            "New status",
        ),
        (
            View::Projects,
            |t, w, cx| t.open_project_dialog(None, w, cx),
            Role::Dialog,
            "New project",
        ),
        (
            View::MyIssues,
            |t, w, cx| t.open_palette(w, cx),
            Role::Dialog,
            "Command menu",
        ),
        (
            View::MyIssues,
            |t, w, cx| t.open_create(None, w, cx),
            Role::Dialog,
            "New issue",
        ),
    ];
    for (page, open, role, name) in cases {
        go(&view, vcx, page);
        assert!(dialogs(vcx).is_empty(), "before {name}");
        view.update_in(vcx, open);
        settle(&view, vcx, true);
        let shown = dialogs(vcx);
        let said: Vec<_> = shown.iter().map(|d| (d.role(), d.label())).collect();
        assert_eq!(said, [(Some(role), Some(name))]);
        let area = shown[0].bounds();
        for step in 0..12 {
            vcx.simulate_keystrokes("tab");
            settle(&view, vcx, false);
            let outside: Vec<_> = vcx.update(|window, _| {
                controls(window)
                    .into_iter()
                    .filter(|c| c.role() != Some(role))
                    .filter(|c| {
                        // Controls drawn without a focus binding cannot be asked.
                        matches!(c.role(), Some(Role::Button | Role::Switch | Role::CheckBox))
                            && !area.contains(&c.bounds().center())
                    })
                    .filter_map(|c| c.label().map(str::to_string).zip(c.focused()))
                    .filter(|(_, focused)| *focused)
                    .collect()
            });
            assert!(outside.is_empty(), "{name}, Tab {step}: {outside:?}");
            // Fields are not observed yet: the keyboard must still be in the dialog's context.
            let contexts = vcx.update(|window, _| format!("{:?}", window.context_stack()));
            assert!(
                contexts.contains("Dialog"),
                "{name}, Tab {step}: {contexts}"
            );
        }
        vcx.simulate_keystrokes("escape");
        settle(&view, vcx, true);
        settle(&view, vcx, true);
        assert!(dialogs(vcx).is_empty(), "Escape closes {name}");
    }
}

#[gpui::test]
fn a_confirmation_is_an_alert_dialog_that_reads_its_question(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    go(&view, vcx, View::Settings(SettingsPage::Labels));
    view.update(vcx, |t, cx| {
        let label = *t.lookup.labels.keys().next().expect("a label");
        t.settings.dialog = Some(Dialog::Confirm(Confirm::DeleteLabel(label)));
        cx.notify();
    });
    settle(&view, vcx, true);
    let shown = dialogs(vcx);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].role(), Some(Role::AlertDialog));
    assert_eq!(shown[0].label(), Some("Delete label"));
    let question = shown[0].description().expect("the question");
    assert!(question.starts_with("Delete"), "{question}");
}
