//! Settings and saved-view flows on `TestAppContext`: display options of saved views (apply on open,
//! save / revert, old views), their own filter chips, the team estimate scale and the confirm
//! dialogs of server-held lists.
use super::*;
use crate::app::{EstimateScale, PickerKind};
use crate::data::{Clause, DisplayOpts, Filter, FilterField, Grouping, OrderBy, Val, ViewScope};
use crate::data::{SettingsPage, view_display, view_json};
use crate::screens::settings::{Automation, Confirm, Dialog};
use crate::services::api_admin::PendingInvite;
use gpui::Entity;
use protocol::Op;

type App_ = Entity<Tracklet>;

fn stored(fx: &Fixture, view: Uuid) -> String {
    fx.sync.read(|c| {
        c.pool
            .get(ModelKind::View, view)
            .unwrap()
            .str("filter")
            .to_string()
    })
}

/// Create a view from "priority = urgent" while the list is grouped by `grouping`, board or not.
fn make_view(t: &App_, vcx: &mut VisualTestContext, grouping: Grouping, board: bool) -> Uuid {
    t.update_in(vcx, |t, window, cx| {
        let team = Uuid::from_u128(2);
        t.set_view(View::Team(team), window, cx);
        t.set_display_opts(|d| d.grouping = grouping, cx);
        t.apply_filter(|f, _| f.priority = Some(1), cx);
        if board {
            t.set_layout_mode(true, window, cx);
        }
        let id = t
            .save_view_as("Urgent".into(), ViewScope::Personal, cx)
            .unwrap();
        // Back to the defaults: the view must bring its own options.
        t.set_view(View::Team(team), window, cx);
        t.clear_filters(cx);
        t.set_display_opts(|d| *d = DisplayOpts::default(), cx);
        id
    })
}

#[gpui::test]
fn saved_view_applies_its_display_and_gives_the_list_back(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = make_view(&view, vcx, Grouping::Priority, true);
    let saved = view_display(&stored(&fx, id)).expect("display stored");
    assert!(saved.board && saved.grouping == Grouping::Priority);

    view.update_in(vcx, |t, window, cx| {
        t.set_display_opts(|d| d.ordering = OrderBy::Title, cx);
        let list = t.fx.display;
        t.set_view(View::Saved(id), window, cx);
        assert_eq!(t.fx.display, saved, "applied on open");
        assert!(t.showing_board());
        assert!(!t.view_has_unsaved());
        assert_eq!(t.chip_clauses().len(), 1, "the view's own chip shows");
        assert_eq!(t.window_state_snapshot_display(), list, "not persisted");
        t.set_view(View::MyIssues, window, cx);
        assert_eq!(t.fx.display, list, "other lists keep theirs");
        assert!(!t.showing_board());
    });
}

impl Tracklet {
    /// The display options `window.json` would store right now.
    fn window_state_snapshot_display(&self) -> DisplayOpts {
        let s = self.window_state_snapshot();
        let w = &s.workspaces[&self.workspace_id().to_string()];
        serde_json::from_str(&w.display).unwrap()
    }
}

#[gpui::test]
fn display_changes_are_unsaved_until_saved_or_reverted(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = make_view(&view, vcx, Grouping::Priority, false);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Saved(id), window, cx);
        t.toggle_list_board(window, cx);
        assert!(t.showing_board() && t.view_has_unsaved(), "layout counts");
        t.revert_view_changes(cx);
        assert!(!t.showing_board() && !t.view_has_unsaved());
        t.set_display_opts(|d| d.props.toggle(0), cx);
        assert!(t.view_has_unsaved(), "shown properties count");
        // The unsaved state survives a trip elsewhere.
        t.set_view(View::MyIssues, window, cx);
        assert_eq!(t.fx.display, DisplayOpts::default());
        t.set_view(View::Saved(id), window, cx);
        assert!(!t.fx.display.props.priority && t.view_has_unsaved());
        t.save_view_changes(cx);
        assert!(!t.view_has_unsaved());
        assert!(!t.fx.display.props.priority);
    });
    let d = view_display(&stored(&fx, id)).unwrap();
    assert!(!d.props.priority && d.grouping == Grouping::Priority);
}

#[gpui::test]
fn a_view_chip_can_be_edited_removed_and_reverted(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = make_view(&view, vcx, Grouping::Status, false);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Saved(id), window, cx);
        let narrow = t.issue_count;
        t.edit_chip(
            0,
            |c, j| {
                c.remove(j);
            },
            cx,
        );
        assert!(t.chip_clauses().is_empty() && t.view_has_unsaved());
        assert!(t.issue_count >= narrow);
        t.revert_view_changes(cx);
        assert_eq!(t.chip_clauses().len(), 1);
        assert_eq!(t.issue_count, narrow);
        // An ad-hoc chip sits after the view's and is edited on its own.
        t.apply_filter(|f, _| f.unassigned = true, cx);
        t.edit_chip(1, |c, j| c[j].toggle(Val::Me), cx);
        assert_eq!(t.chip_clauses()[1].vals, vec![Val::Unset, Val::Me]);
        assert_eq!(t.view_clauses().len(), 1);
        t.edit_chip(0, |c, j| c[j].toggle(Val::Int(2)), cx);
        t.save_view_changes(cx);
        assert!(!t.view_has_unsaved() && t.filter.is_empty());
        assert_eq!(t.view_clauses().len(), 2);
    });
    let f = Filter::from_json(&stored(&fx, id));
    assert_eq!(f.clauses[0].vals, vec![Val::Int(1), Val::Int(2)]);
    assert_eq!(f.clauses[1].field, FilterField::Assignee);
}

#[gpui::test]
fn old_views_follow_the_list_display_and_remote_changes_apply(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = Uuid::from_u128(900);
    let filter = Filter {
        clauses: vec![Clause::new(FilterField::Priority, vec![Val::Int(1)])],
        ..Default::default()
    };
    let old = model::View {
        id,
        owner_id: fx.me,
        team_id: None,
        name: "Old".into(),
        // Exactly what earlier versions wrote: no `display` key.
        filter: filter.to_json(),
        shared: false,
    };
    view.update_in(vcx, |t, window, cx| {
        t.mutate(
            vec![Op::Insert {
                model: ModelKind::View,
                id,
                fields: old.to_fields(),
            }],
            cx,
        );
        t.set_display_opts(|d| d.grouping = Grouping::Assignee, cx);
        t.set_view(View::Saved(id), window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::Assignee);
        assert!(!t.view_has_unsaved(), "nothing to save just by opening");
        // Someone else saves display options: an untouched page follows.
        let remote = DisplayOpts {
            grouping: Grouping::None,
            ..Default::default()
        };
        t.mutate(
            vec![Op::Update {
                model: ModelKind::View,
                id,
                fields: Fields::from([(
                    "filter".to_string(),
                    Value::Str(view_json(&filter, &remote)),
                )]),
            }],
            cx,
        );
        assert_eq!(t.fx.display, remote);
        assert!(!t.view_has_unsaved());
        t.set_view(View::MyIssues, window, cx);
        assert_eq!(t.fx.display.grouping, Grouping::Assignee);
    });
}

#[gpui::test]
fn team_estimate_scale_drives_the_picker(cx: &mut TestAppContext) {
    if std::env::var_os("TRACKLET_ESTIMATE_SCALE").is_some() {
        return; // the override is meant to win
    }
    let (fx, view, vcx) = boot(cx);
    let team = Uuid::from_u128(2);
    view.update(vcx, |t, cx| {
        assert_eq!(t.estimate_scale(Some(team)), EstimateScale::Fibonacci);
        t.set_team_estimate_scale(team, EstimateScale::TShirt, cx);
        assert_eq!(t.estimate_scale(Some(team)), EstimateScale::TShirt);
        t.set_team_estimate_scale(team, EstimateScale::Linear, cx);
    });
    let rows = fx
        .sync
        .read(|c| c.pool.all(ModelKind::TeamEstimate).count());
    assert_eq!(rows, 1, "one row per team, updated in place");
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Team(team), window, cx);
        t.open_picker(PickerKind::Estimate, window, cx);
        let labels: Vec<String> = t
            .picker
            .as_ref()
            .unwrap()
            .all
            .iter()
            .map(|o| o.label.clone())
            .collect();
        assert_eq!(labels.len(), 6, "none plus five linear values: {labels:?}");
        assert_eq!(labels[5], "5 points");
    });
}

#[gpui::test]
fn team_automations_are_chosen_on_the_team_page(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let team = Uuid::from_u128(2);
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Teams, window, cx);
        t.settings.team_sel = Some(team);
        t.settings_seed(cx);
    });
    vcx.run_until_parked();
    let rule = |view: &App_, vcx: &mut VisualTestContext, which| {
        view.read_with(vcx, |t, _| t.team_automation(team, which))
    };
    assert_eq!(rule(&view, vcx, Automation::Close), 0);
    view.update(vcx, |t, cx| {
        t.set_team_automation(team, Automation::Archive, 90, cx);
        t.set_team_automation(team, Automation::Close, 180, cx);
    });
    assert_eq!(rule(&view, vcx, Automation::Close), 180);
    assert_eq!(rule(&view, vcx, Automation::Archive), 90);
    let rows = fx
        .sync
        .read(|c| c.pool.all(ModelKind::TeamAutomation).count());
    assert_eq!(rows, 1, "one row per team, updated in place");
}

#[gpui::test]
fn revoking_confirms_first_and_keeps_the_row_when_the_server_refuses(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let invite = PendingInvite {
        id: Uuid::from_u128(1),
        email: "nina@acme.test".into(),
        role: ROLE_MEMBER,
        created_at: 0,
        expires_at: 86_400_000,
        invited_by: None,
    };
    let confirm = Confirm::RevokeInvite {
        id: invite.id,
        email: invite.email.clone(),
    };
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Members, window, cx);
        let seq = t.settings.invites.begin();
        t.settings.invites.finish(seq, Ok(vec![invite]));
        t.open_remote_confirm(confirm.clone(), cx);
    });
    vcx.run_until_parked();
    view.update(vcx, |t, cx| {
        t.remote_confirm_done(confirm.clone(), Err("admins only".into()), cx);
        assert_eq!(t.settings.invites.items.len(), 1);
        assert_eq!(t.settings.error.as_deref(), Some("admins only"));
        assert_eq!(t.settings.dialog, Some(Dialog::Confirm(confirm.clone())));
        t.remote_confirm_done(confirm.clone(), Ok(None), cx);
        assert!(t.settings.invites.items.is_empty());
        assert_eq!(t.settings.dialog, None);
    });
    // A copied link lands on the clipboard.
    let link = Confirm::InviteLink {
        id: Uuid::from_u128(2),
        email: "omar@acme.test".into(),
    };
    view.update(vcx, |t, cx| {
        t.open_remote_confirm(link.clone(), cx);
        t.remote_confirm_done(link, Ok(Some("tracklet://invite/inv_x".into())), cx);
    });
    let copied = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("tracklet://invite/inv_x"));
}
