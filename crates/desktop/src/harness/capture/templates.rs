//! `--route templates [--state new|edit|create|pick|palette]`: the templates settings page, the
//! editor, and a new issue filled from a template, over a few seeded templates.
//!
//! Owns: `templates_state`. Called from `routes`.
//! Not allowed: window creation or saving.
use crate::app::{PickerKind, Tracklet};
use crate::data::SettingsPage;
use gpui::{Context, Window};
use model::{Entity as _, IssueTemplate, ModelKind};
use uuid::Uuid;

/// Handle the `templates` route. `false` for any other route.
pub(super) fn templates_state(
    t: &mut Tracklet,
    route: &str,
    state: Option<&str>,
    window: &mut Window,
    cx: &mut Context<Tracklet>,
) -> bool {
    if route != "templates" {
        return false;
    }
    let first = seed(t, cx);
    if matches!(state, None | Some("new" | "edit")) {
        t.open_settings_page(SettingsPage::Templates, window, cx);
    }
    let team = t.lookup.teams.first().map(|x| x.id);
    match state {
        Some("new") => t.open_template_editor(None, None, window, cx),
        Some("edit") => t.open_template_editor(Some(first), team, window, cx),
        Some("create") => t.open_create_from_template(first, window, cx),
        Some("pick") => {
            t.open_create(None, window, cx);
            t.open_picker(PickerKind::Template, window, cx);
        }
        Some("palette") => {
            t.open_picker(PickerKind::Template, window, cx);
            if let Some(p) = &mut t.picker {
                p.in_palette = true;
                p.anchor = None;
            }
        }
        _ => {}
    }
    true
}

/// A team bug report (returned) and two workspace templates.
fn seed(t: &mut Tracklet, cx: &mut Context<Tracklet>) -> Uuid {
    let team = t.lookup.teams.first().map(|x| x.id);
    let label = |name: &str| {
        let found = t.lookup.labels.values().find(|l| l.name == name);
        found.map(|l| l.id)
    };
    let bug: Vec<Uuid> = label("Bug").into_iter().collect();
    let started = team.and_then(|team| {
        let states = t.lookup.states_by_team.get(&team)?;
        states
            .iter()
            .copied()
            .find(|s| t.lookup.states[s].kind == model::STATE_TODO)
    });
    let template = |n: u128, name: &str, team: Option<Uuid>| IssueTemplate {
        id: Uuid::from_u128(0x7e00 + n),
        team_id: team,
        name: name.into(),
        title: String::new(),
        description: String::new(),
        priority: 0,
        state_id: None,
        assignee_id: None,
        label_ids: vec![],
        project_id: None,
        estimate: None,
        sub_issues: String::new(),
        created_at: 0,
    };
    let mut report = template(1, "Bug report", team);
    report.title = "Bug: ".into();
    report.description = "Steps to reproduce:\n\nWhat I expected:\n\nWhat happened:".into();
    report.priority = 2;
    report.state_id = started;
    report.assignee_id = Some(t.me);
    report.label_ids = bug;
    report.estimate = Some(2);
    report.sub_issues = "Reproduce\nWrite a failing test\nFix and verify".into();
    let mut release = template(2, "Release checklist", None);
    release.title = "Release".into();
    release.sub_issues = "Update the changelog\nTag the build\nAnnounce".into();
    let mut request = template(3, "Customer request", None);
    request.description = "Who asked, and what they are trying to do.".into();
    let first = report.id;
    let ops = [report, release, request]
        .into_iter()
        .map(|x| protocol::Op::Insert {
            model: ModelKind::IssueTemplate,
            id: x.id,
            fields: x.to_fields(),
        })
        .collect();
    t.mutate(ops, cx);
    first
}
