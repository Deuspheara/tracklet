//! Key routing harness: every text-editing host in the app is opened through its real path, then the
//! string `TYPED` (made of list/global shortcut letters) is typed. The text must land in the input and
//! nothing else may happen (no picker, navigation, status change). Esc must then close or blur it.
//! Also lints `keymap.default.json`: printable bindings without modifiers must be `!TextInput`-guarded.
//! Sign-in / onboarding inputs live in `auth_typing_tests.rs`.
use super::*;
use crate::app::{Overlay, PickerKind, RelKind};
use crate::data::{FilterField, SettingsPage};
use crate::screens::filters::{Menu, MenuKind, Sub};
use gpui::{Context, Window};
use protocol::Op;
use ui::TextInput;

pub(super) const TYPED: &str = "sapledrjkgxv/?[]cC1 ";

/// Real ids for the project, milestone and cycle the dialog hosts need.
const PROJECT: uuid::Uuid = uuid::Uuid::from_u128(900);
const MILESTONE: uuid::Uuid = uuid::Uuid::from_u128(901);
const CYCLE: uuid::Uuid = uuid::Uuid::from_u128(902);

type Open = fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>);

/// All text inputs of the app, to find the focused one generically.
fn all_inputs(t: &Tracklet) -> Vec<gpui::Entity<TextInput>> {
    let mut v = vec![
        t.palette.clone(),
        t.search.input.clone(),
        t.help.input.clone(),
        t.agent.prompt.clone(),
        t.proj.name.clone(),
        t.proj.summary.clone(),
        t.proj.start.clone(),
        t.proj.target.clone(),
    ];
    let s = &t.settings;
    for f in [
        &s.member_q,
        &s.label_q,
        &s.invite,
        &s.name,
        &s.key,
        &s.ws_name,
        &s.prof_name,
        &s.team_name,
        &s.team_key,
        &s.token_name,
    ] {
        v.push(f.input.clone());
    }
    if let Some(c) = &t.create {
        v.push(c.title.clone());
        v.push(c.desc.clone());
        v.push(c.sub_issues.clone());
        v.extend(c.template.as_ref().map(|e| e.name.clone()));
    }
    v.extend(t.init_ui.inputs().map(|i| i.clone()));
    if let Some(p) = &t.picker {
        v.push(p.input.clone());
    }
    if let Some(d) = &t.detail {
        v.extend([
            d.title.clone(),
            d.desc.clone(),
            d.comment.clone(),
            d.sub_input.clone(),
        ]);
        if let Some((_, e)) = &d.editing {
            v.push(e.clone());
        }
    }
    v
}

/// Text of the focused input, `None` when no text input has focus.
fn focused_text(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> Option<String> {
    vcx.update(|window, cx| {
        all_inputs(view.read(cx))
            .iter()
            .find(|i| i.read(cx).is_focused(window))
            .map(|i| i.read(cx).text().to_string())
    })
}

/// Everything a stray shortcut could change.
fn shot(fx: &Fixture, t: &Tracklet) -> String {
    let states: Vec<_> = fx.issues.iter().map(|i| state_of(fx, *i)).collect();
    format!(
        "overlay_none={} picker={:?} view={:?} detail={:?} cursor={} multi={} create={} dlg={:?} sdlg={:?} help={} menu={} sub={}{:?}",
        t.overlay == Overlay::None,
        t.picker.as_ref().map(|p| p.kind.clone()),
        t.view,
        t.detail.as_ref().map(|d| d.id),
        t.cursor,
        t.multi.len(),
        t.create.is_some(),
        t.proj.dlg,
        t.settings.dialog,
        t.help.open,
        t.fx.menu.is_some(),
        t.detail.as_ref().is_some_and(|d| d.sub_composing),
        states
    )
}

struct Host {
    name: &'static str,
    /// Keystrokes that reach the host (run first).
    keys: &'static str,
    /// Direct opener for hosts without a shortcut (the same function the UI calls).
    open: Option<Open>,
    /// Expected input text; `None` = typed text verbatim.
    expect: Option<&'static str>,
    /// Escape presses that must leave no text input focused.
    esc: usize,
}

const fn host(name: &'static str, keys: &'static str, open: Option<Open>) -> Host {
    Host {
        name,
        keys,
        open,
        expect: None,
        esc: 1,
    }
}

/// An input that is part of a settings page: Esc hands focus back to the app.
const fn page_input(name: &'static str, open: Open) -> Host {
    host(name, "", Some(open))
}

/// A settings search box: the first Esc empties it, the second leaves it.
const fn page_search(name: &'static str, open: Open) -> Host {
    Host {
        esc: 2,
        ..page_input(name, open)
    }
}

fn run(h: &Host, cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes(h.keys);
    if let Some(open) = h.open {
        view.update_in(vcx, open);
        vcx.run_until_parked();
    }
    let before = view.read_with(vcx, |t, _| shot(&fx, t));
    let initial = focused_text(&view, vcx)
        .unwrap_or_else(|| panic!("[{}] opening it did not focus a text input", h.name));
    vcx.simulate_input(TYPED);
    let text = focused_text(&view, vcx)
        .unwrap_or_else(|| panic!("[{}] lost the focused text input while typing", h.name));
    let want = h
        .expect
        .map_or_else(|| format!("{initial}{TYPED}"), str::to_string);
    assert_eq!(text, want, "[{}] typed text did not land verbatim", h.name);
    let after = view.read_with(vcx, |t, _| shot(&fx, t));
    assert_eq!(before, after, "[{}] typing triggered a shortcut", h.name);
    for _ in 0..h.esc {
        vcx.simulate_keystrokes("escape");
    }
    assert!(
        h.esc == 0 || focused_text(&view, vcx).is_none(),
        "[{}] Esc left the text input focused",
        h.name
    );
}

/// Insert the project, milestone and cycle the dialog hosts work on (once).
fn seed(t: &mut Tracklet, cx: &mut Context<Tracklet>) {
    let team = team(t);
    let today = crate::data::today();
    let project = Project {
        id: PROJECT,
        name: "Roadmap".into(),
        summary: "Plan".into(),
        state: 1,
        lead_id: None,
        start_date: Some(today - 5),
        target_date: Some(today + 30),
        color: "#5e6ad2".into(),
        archived_at: None,
    };
    let milestone = Milestone {
        id: MILESTONE,
        project_id: PROJECT,
        name: "Alpha".into(),
        description: None,
        target_date: None,
        sort_key: fracindex::between(None, None),
        completed_at: None,
    };
    let cycle = Cycle {
        id: CYCLE,
        team_id: team,
        number: 1,
        name: "Cycle 1".into(),
        starts_at: today - 1,
        ends_at: today + 13,
    };
    t.mutate(
        vec![
            Op::Insert {
                model: ModelKind::Project,
                id: PROJECT,
                fields: project.to_fields(),
            },
            Op::Insert {
                model: ModelKind::Milestone,
                id: MILESTONE,
                fields: milestone.to_fields(),
            },
            Op::Insert {
                model: ModelKind::Cycle,
                id: CYCLE,
                fields: cycle.to_fields(),
            },
        ],
        cx,
    );
}

fn open_project_page(t: &mut Tracklet, w: &mut Window, cx: &mut Context<Tracklet>) {
    seed(t, cx);
    t.open_project(PROJECT, w, cx);
}

/// A comment of mine on the open issue.
fn add_comment(t: &mut Tracklet, cx: &mut Context<Tracklet>) -> uuid::Uuid {
    let issue = t.detail.as_ref().expect("detail open").id;
    let body = model::richtext::RichDoc::from_snapshot(&[]).snapshot();
    t.add_comment_body(issue, body, None, cx)
        .expect("comment added")
}

macro_rules! typing_hosts {
    ($($id:ident => $host:expr;)*) => {$(
        #[gpui::test]
        fn $id(cx: &mut TestAppContext) {
            run(&$host, cx);
        }
    )*};
}

fn team(t: &Tracklet) -> uuid::Uuid {
    t.lookup.teams[0].id
}

typing_hosts! {
    sub_issue_composer => host("sub-issue composer", "enter shift-c", None);
    create_modal_title => host("create title", "c", None);
    search_page => Host { esc: 2, ..host("search", "/", None) };
    palette => host("palette", "cmd-k", None);
    help_sheet => host("help search", "?", None);
    picker_status => host("status picker", "s", None);
    picker_priority => host("priority picker", "p", None);
    picker_assignee => host("assignee picker", "a", None);
    picker_label => host("label picker", "l", None);
    picker_due => host("due picker", "d", None);
    picker_estimate => host("estimate picker", "shift-e", None);
    picker_relation_type => host("relation type picker", "r", None);
    detail_picker_status => host("detail status picker", "enter s", None);
    picker_project => host("project picker", "", Some(|t, w, c| t.open_picker(PickerKind::Project, w, c)));
    picker_cycle => host("cycle picker", "", Some(|t, w, c| t.open_picker(PickerKind::Cycle, w, c)));
    picker_delegate => host("delegate picker", "", Some(|t, w, c| t.open_picker(PickerKind::Delegate, w, c)));
    picker_parent => host("parent picker", "", Some(|t, w, c| t.open_picker(PickerKind::Parent, w, c)));
    picker_team => host("team picker", "", Some(|t, w, c| t.open_picker(PickerKind::Team, w, c)));
    picker_relation_search => host("relation search", "", Some(|t, w, c| t.open_picker(PickerKind::Relation(RelKind::Blocks), w, c)));
    picker_go_to_project => host("project switcher", "", Some(|t, w, c| t.open_switcher(crate::app::GoKind::Project, w, c)));
    detail_title => host("detail title", "enter", Some(|t, w, c| {
        if let Some(d) = &t.detail { crate::app::focus_input(&d.title, w, c); }
    }));
    detail_description => host("rich description", "enter", Some(|t, w, c| {
        if let Some(d) = &t.detail { crate::app::focus_input(&d.desc, w, c); }
    }));
    comment_composer => host("comment composer", "enter", Some(|t, w, c| {
        if let Some(d) = &t.detail { crate::app::focus_input(&d.comment, w, c); }
    }));
    create_modal_description => host("create description", "c", Some(|t, w, c| {
        if let Some(s) = &t.create { crate::app::focus_input(&s.desc, w, c); }
    }));
    template_name => host("template name", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Templates, w, c);
        t.open_template_editor(None, None, w, c);
    }));
    template_sub_issues => host("template sub-issues", "", Some(|t, w, c| {
        t.open_template_editor(None, None, w, c);
        if let Some(s) = &t.create { crate::app::focus_input(&s.sub_issues, w, c); }
    }));
    settings_invite => host("invite dialog", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Members, w, c);
        t.open_invite(w, c);
    }));
    settings_label => host("label dialog", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Labels, w, c);
        t.open_label_dialog(None, None, w, c);
    }));
    settings_team => host("team dialog", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Teams, w, c);
        t.open_team_dialog(w, c);
    }));
    settings_state => host("state dialog", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Teams, w, c);
        let tm = team(t);
        t.open_state_dialog(tm, None, w, c);
    }));
    settings_token => host("token dialog", "", Some(|t, w, c| {
        t.open_settings_page(SettingsPage::Tokens, w, c);
        t.open_token_dialog(w, c);
    }));
    project_dialog => host("project dialog", "g p", Some(|t, w, c| t.open_project_dialog(None, w, c)));
    cycle_dialog => host("cycle dialog", "g c", Some(|t, w, c| t.open_cycle_dialog(None, w, c)));
    initiative_dialog => host("initiative dialog", "g n", Some(|t, w, c| t.open_initiative_dialog(None, w, c)));
    initiative_summary => host("initiative summary", "g n", Some(|t, w, c| {
        t.open_initiative_dialog(None, w, c);
        crate::app::focus_input(&t.init_ui.summary, w, c);
    }));
    initiative_description => host("initiative description", "g n", Some(|t, w, c| {
        t.open_initiative_dialog(None, w, c);
        crate::app::focus_input(&t.init_ui.description, w, c);
    }));
    initiative_target => host("initiative target date", "g n", Some(|t, w, c| {
        t.open_initiative_dialog(None, w, c);
        crate::app::focus_input(&t.init_ui.target, w, c);
    }));
    initiative_update => host("initiative update", "g n", Some(|t, w, c| {
        let draft = crate::app::InitiativeDraft {
            name: "Grow".into(),
            summary: String::new(),
            description: String::new(),
            status: model::INITIATIVE_ACTIVE,
            owner: None,
            target: None,
            color: "#5e6ad2".into(),
            parent: None,
        };
        let id = t.create_initiative(draft, c).expect("created");
        t.open_initiative_update_dialog(id, w, c);
    }));
    milestone_dialog => host("milestone dialog", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_milestone_dialog(PROJECT, None, w, c);
    }));
    milestone_edit_name => host("milestone edit name", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_milestone_dialog(PROJECT, Some(MILESTONE), w, c);
    }));
    milestone_description => host("milestone description", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_milestone_dialog(PROJECT, None, w, c);
        crate::app::focus_input(&t.proj.summary, w, c);
    }));
    milestone_target => host("milestone target date", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_milestone_dialog(PROJECT, None, w, c);
        crate::app::focus_input(&t.proj.target, w, c);
    }));
    update_dialog => host("update dialog", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_update_dialog(PROJECT, w, c);
    }));
    project_edit_summary => host("project edit summary", "", Some(|t, w, c| {
        open_project_page(t, w, c);
        t.open_project_dialog(Some(PROJECT), w, c);
        crate::app::focus_input(&t.proj.summary, w, c);
    }));
    project_start_date => host("project start date", "g p", Some(|t, w, c| {
        t.open_project_dialog(None, w, c);
        crate::app::focus_input(&t.proj.start, w, c);
    }));
    project_target_date => host("project target date", "g p", Some(|t, w, c| {
        t.open_project_dialog(None, w, c);
        crate::app::focus_input(&t.proj.target, w, c);
    }));
    cycle_start_date => host("cycle start date", "g c", Some(|t, w, c| {
        t.open_cycle_dialog(None, w, c);
        crate::app::focus_input(&t.proj.start, w, c);
    }));
    add_to_cycle_search => host("add to cycle search", "g c", Some(|t, w, c| {
        seed(t, c);
        t.open_add_to_cycle(CYCLE, w, c);
    }));
    picker_milestone => host("milestone picker", "", Some(|t, w, c| {
        seed(t, c);
        let issue = t.query.ids()[0];
        t.set_field(&[issue], "project_id", model::Value::Id(PROJECT), c);
        t.open_picker_for(PickerKind::Milestone, vec![issue], w, c);
    }));
    comment_edit => host("comment edit", "enter", Some(|t, w, c| {
        let id = add_comment(t, c);
        t.start_comment_edit(id, w, c);
    }));
    comment_reply => host("comment reply", "enter", Some(|t, w, c| {
        let id = add_comment(t, c);
        t.start_reply(id, w, c);
    }));
    settings_member_search => page_search("member search", |t, w, c| {
        t.open_settings_page(SettingsPage::Members, w, c);
        crate::app::focus_input(&t.settings.member_q.input, w, c);
    });
    settings_label_search => page_search("label search", |t, w, c| {
        t.open_settings_page(SettingsPage::Labels, w, c);
        crate::app::focus_input(&t.settings.label_q.input, w, c);
    });
    settings_workspace_name => page_input("workspace name", |t, w, c| {
        t.open_settings_page(SettingsPage::Workspace, w, c);
        crate::app::focus_input(&t.settings.ws_name.input, w, c);
    });
    settings_profile_name => page_input("profile name", |t, w, c| {
        t.open_settings_page(SettingsPage::Profile, w, c);
        crate::app::focus_input(&t.settings.prof_name.input, w, c);
    });
    settings_team_name => page_input("team rename", |t, w, c| {
        t.open_settings_page(SettingsPage::Teams, w, c);
        t.settings.team_sel = Some(team(t));
        crate::app::focus_input(&t.settings.team_name.input, w, c);
    });
    settings_team_key => page_input("team key", |t, w, c| {
        t.open_settings_page(SettingsPage::Teams, w, c);
        t.settings.team_sel = Some(team(t));
        crate::app::focus_input(&t.settings.team_key.input, w, c);
    });
    agent_prompt => page_input("agent prompt", |t, w, c| {
        t.set_view(View::Agent(None), w, c);
    });
    view_dialog => host("save view dialog", "", Some(|t, _w, c| t.open_save_view_dialog(None, c)));
}

/// Filter menu search (not a `TextInput`: the menu's own key handler).
#[gpui::test]
fn filter_menu_search_takes_letters(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("f");
    let before = view.read_with(vcx, |t, _| shot(&fx, t));
    vcx.simulate_input(TYPED);
    view.read_with(vcx, |t, _| {
        assert_eq!(
            shot(&fx, t),
            before,
            "filter menu: typing triggered a shortcut"
        );
        let m = t.fx.menu.as_ref().expect("menu stays open");
        assert_eq!(m.q[0], TYPED, "filter menu search text");
    });
    vcx.simulate_keystrokes("escape escape");
    view.read_with(vcx, |t, _| assert!(t.fx.menu.is_none()));
}

#[gpui::test]
fn display_popover_swallows_letters(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("v");
    view.read_with(vcx, |t, _| {
        assert!(t.fx.menu.is_some(), "display popover open")
    });
    let before = view.read_with(vcx, |t, _| (t.view.clone(), t.cursor, t.picker.is_none()));
    // No space: Space activates the focused control of a menu by design.
    vcx.simulate_input("sapledrjkgxv/?[]cC1");
    view.read_with(vcx, |t, _| {
        assert_eq!((t.view.clone(), t.cursor, t.picker.is_none()), before);
        assert!(t.create.is_none() && t.overlay == Overlay::None);
    });
    let _ = &fx;
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| assert!(t.fx.menu.is_none()));
}

/// The searches inside list-style menus are not `TextInput`s either: filter value submenu, the
/// title search, a filter chip's value menu and the context menu's assignee search.
#[gpui::test]
fn filter_value_and_context_menu_searches_take_letters(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let cases: [(&str, Open); 4] = [
        ("filter value submenu", |t, w, c| {
            t.open_menu(Menu::new(MenuKind::Filter), w, c);
            t.open_submenu(Sub::Field(FilterField::Assignee), true, c);
        }),
        ("title filter", |t, w, c| {
            t.open_menu(Menu::new(MenuKind::Filter), w, c);
            t.open_submenu(Sub::Field(FilterField::Title), true, c);
        }),
        ("chip value menu", |t, w, c| {
            let mut m = Menu::new(MenuKind::Value(0));
            m.solo = true;
            m.level = 1;
            m.sub = Some(Sub::Field(FilterField::Priority));
            t.open_menu(m, w, c);
        }),
        ("context menu assignee search", |t, w, c| {
            let id = t.query.ids()[0];
            t.open_context_menu(id, gpui::point(gpui::px(200.), gpui::px(200.)), w, c);
            t.open_submenu(Sub::Assign, true, c);
        }),
    ];
    for (name, open) in cases {
        view.update_in(vcx, open);
        vcx.run_until_parked();
        let before = view.read_with(vcx, |t, _| shot(&fx, t));
        vcx.simulate_input(TYPED);
        view.read_with(vcx, |t, _| {
            let m =
                t.fx.menu
                    .as_ref()
                    .unwrap_or_else(|| panic!("[{name}] closed"));
            assert_eq!(m.q[1], TYPED, "[{name}] search text");
            assert_eq!(shot(&fx, t), before, "[{name}] typing triggered a shortcut");
        });
        vcx.simulate_keystrokes("escape escape escape");
        view.read_with(vcx, |t, _| assert!(t.fx.menu.is_none(), "[{name}] Esc"));
    }
}

#[test]
fn keymap_printable_bindings_are_guarded_against_text_inputs() {
    let src = include_str!("../../keymap.default.json");
    let entries: Vec<serde_json::Value> = serde_json::from_str(src).unwrap();
    let mut bad = vec![];
    for e in entries {
        let ctx = e["context"].as_str().unwrap_or("");
        let guarded = ctx.contains("!TextInput");
        // Contexts text inputs are never inside, or whose own input is the target.
        let exempt = ctx.contains("TextInput") && !guarded;
        for (keys, _) in e["bindings"].as_object().unwrap() {
            let plain = keys.split(' ').any(|k| {
                let mut parts: Vec<&str> = k.split('-').collect();
                let key = parts.pop().unwrap_or("");
                let key = if key.is_empty() { "-" } else { key };
                let mods = parts
                    .iter()
                    .any(|m| matches!(*m, "cmd" | "ctrl" | "alt" | "secondary"));
                let printable = key.chars().count() == 1
                    || matches!(
                        key,
                        "space" | "enter" | "backspace" | "delete" | "down" | "up"
                    );
                !mods && printable
            });
            if plain && !guarded && !exempt {
                bad.push(format!("{ctx}: {keys}"));
            }
        }
    }
    assert!(bad.is_empty(), "unguarded printable bindings: {bad:?}");
}
