//! What a member is offered: no delete on what others made, no one who left in pickers, and a
//! refused change shown in the person's language with the row back.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::boot;
use crate::app::IssueCmd;
use crate::i18n;
use gpui::TestAppContext;
use model::*;
use protocol::{Op, ServerMsg};
use uuid::Uuid;

fn join(id: u128, user: Uuid, team: Option<Uuid>) -> Op {
    let row = Membership {
        id: Uuid::from_u128(id),
        user_id: user,
        team_id: team,
        role: ROLE_MEMBER,
    };
    Op::Insert {
        model: ModelKind::Membership,
        id: row.id,
        fields: row.to_fields(),
    }
}

#[gpui::test]
fn a_member_deletes_only_what_they_made(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (mine, theirs) = (fx.issues[0], fx.issues[1]);
    let owner = |id, user| Op::Update {
        model: ModelKind::Issue,
        id,
        fields: [("creator_id".to_string(), Value::Id(user))].into(),
    };
    let ops = vec![owner(mine, fx.me), owner(theirs, Uuid::from_u128(0x99))];
    view.update(vcx, |t, cx| t.mutate(ops, cx));
    view.read_with(vcx, |t, _| {
        assert!(t.may_delete_issues(&[theirs]), "role not synced yet");
        assert!(t.settings_team_ids().is_empty(), "in no team yet");
    });
    let team = Uuid::from_u128(2);
    let ops = vec![join(0x7e01, fx.me, None), join(0x7e02, fx.me, Some(team))];
    view.update(vcx, |t, cx| t.mutate(ops, cx));
    view.update_in(vcx, |t, window, cx| {
        assert!(t.may_delete_issues(&[mine]));
        assert!(!t.may_delete_issues(&[mine, theirs]));
        assert_eq!(t.settings_team_ids(), vec![team]);
        t.open_detail(theirs, window, cx);
        t.run_issue_cmd(IssueCmd::Delete, window, cx);
        assert!(t.fx.menu.is_none(), "no confirmation to answer");
        let why = i18n::t(i18n::MAC_APP_ONLY_THE_CREATOR_DELETES);
        assert!(t.toasts.iter().any(|x| x.0 == why));
    });
}

#[gpui::test]
fn people_without_a_workspace_membership_are_not_offered(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let left = Uuid::from_u128(0x99);
    let fields = [("name".to_string(), Value::Str("Gone".into()))].into();
    let row = Row::new(ModelKind::User, left, fields);
    fx.sync.with_core(|c| c.pool.set(row));
    view.update(vcx, |t, cx| t.on_data(cx));
    let offered = |t: &crate::app::Tracklet| t.lookup.members().any(|u| u.id == left);
    view.read_with(vcx, |t, _| {
        assert!(offered(t), "memberships not synced yet")
    });
    view.update(vcx, |t, cx| t.mutate(vec![join(0x7e01, fx.me, None)], cx));
    view.read_with(vcx, |t, _| {
        assert!(!offered(t));
        assert!(t.lookup.members().any(|u| u.id == fx.me));
        assert_eq!(t.lookup.user_name(left), "Gone", "still named in history");
    });
}

#[gpui::test]
fn a_refused_delete_comes_back_and_says_why(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    let live = || {
        fx.sync
            .read(|c| crate::data::live_issue(&c.pool, issue).is_some())
    };
    view.update(vcx, |t, cx| t.delete_issues(&[issue], cx));
    assert!(!live());
    fx.sync.with_core(|c| {
        let tx_id = c.undo_head().expect("the delete");
        let error = "permission denied: not yours".into();
        c.on_server(ServerMsg::Nack { tx_id, error }, 0);
    });
    view.update(vcx, |t, cx| t.on_data(cx));
    assert!(live(), "the optimistic delete is undone");
    let words = i18n::fill(
        i18n::t(i18n::MAC_APP_CHANGE_REJECTED),
        "reason",
        "permission denied: not yours",
    );
    view.read_with(vcx, |t, _| {
        assert!(t.toasts.iter().any(|x| x.0 == words), "{:?}", t.toasts);
    });
}
