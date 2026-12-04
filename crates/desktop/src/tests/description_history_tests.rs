//! The history of an issue's description (TRK-209) with real clicks: one activity entry per edit,
//! the dialog with what it changed, and a version deleted by an admin only.
use super::sidebar_click_tests::click;
use super::*;
use crate::data::description_versions;
use crate::screens::projects::Dlg;

type App_ = gpui::Entity<Tracklet>;

fn op<E: model::Entity>(row: &E) -> protocol::Op {
    protocol::Op::Insert {
        model: E::META.kind,
        id: row.id(),
        fields: row.to_fields(),
    }
}

/// A version of `issue`'s description by `author`, from `at` for a minute.
fn version(fx: &Fixture, issue: Uuid, n: u128, author: Uuid, at: i64, text: &str) -> protocol::Op {
    let team = fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, issue)
            .and_then(|r| r.id_field("team_id"))
            .unwrap()
    });
    op(&IssueDescriptionVersion {
        id: Uuid::from_u128(0x7d00 + n),
        team_id: team,
        issue_id: issue,
        author_id: author,
        text: text.into(),
        created_at: at,
        updated_at: at + 60_000,
    })
}

fn shows(vcx: &mut VisualTestContext, probe: &str) -> bool {
    vcx.update(|_, cx| ui::bounds_of(cx, probe).is_some())
}

fn dialog(view: &App_, vcx: &mut VisualTestContext) -> Option<Dlg> {
    view.read_with(vcx, |t, _| t.proj.dlg)
}

#[gpui::test]
fn each_edit_of_the_description_shows_what_it_changed(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    ui::force_probes();
    let issue = fx.issues[0];
    let (creator, born) = fx.sync.read(|c| {
        let r = c.pool.get(ModelKind::Issue, issue).unwrap();
        (r.id_field("creator_id").unwrap(), r.int("created_at"))
    });
    // The text it was created with, then my edit: one line changed, one added.
    let ops = vec![
        version(&fx, issue, 1, creator, born, "Goal\nOld step\nKeep"),
        version(
            &fx,
            issue,
            2,
            fx.me,
            born + 3_600_000,
            "Goal\nNew step\nKeep\nMore",
        ),
    ];
    view.update(vcx, |t, cx| t.mutate(ops, cx));
    let kept = fx.sync.read(|c| description_versions(&c.pool, issue));
    assert_eq!(kept.len(), 1, "the original is the creation, not an edit");
    assert_eq!((kept[0].added, kept[0].removed), (2, 1));
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));

    // A member sees the change but may not delete it.
    let membership = Membership {
        id: Uuid::from_u128(0x7e01),
        user_id: fx.me,
        team_id: None,
        role: ROLE_MEMBER,
    };
    view.update(vcx, |t, cx| t.mutate(vec![op(&membership)], cx));
    click(&view, vcx, "desc-version-0");
    let open = Dlg::DescriptionVersion {
        issue,
        version: kept[0].id,
        deleting: false,
    };
    assert_eq!(dialog(&view, vcx), Some(open));
    assert!(shows(vcx, "desc-close"));
    assert!(!shows(vcx, "desc-delete"), "members can't delete a version");
    view.update(vcx, |t, cx| t.delete_description_version(kept[0].id, cx));
    let left = fx.sync.read(|c| description_versions(&c.pool, issue).len());
    assert_eq!(left, 1, "nothing deleted for a member");

    // An admin deletes it, after confirming.
    let admin = protocol::Op::Update {
        model: ModelKind::Membership,
        id: membership.id,
        fields: [("role".to_string(), Value::Int(ROLE_ADMIN))].into(),
    };
    view.update(vcx, |t, cx| t.mutate(vec![admin], cx));
    click(&view, vcx, "desc-close");
    assert_eq!(dialog(&view, vcx), None);
    click(&view, vcx, "desc-version-0");
    click(&view, vcx, "desc-delete");
    let confirm = Dlg::DescriptionVersion {
        issue,
        version: kept[0].id,
        deleting: true,
    };
    assert_eq!(dialog(&view, vcx), Some(confirm));
    click(&view, vcx, "desc-delete-ok");
    assert_eq!(dialog(&view, vcx), None);
    let gone = fx.sync.read(|c| {
        c.pool
            .get(ModelKind::IssueDescriptionVersion, kept[0].id)
            .is_none()
    });
    assert!(gone);
    assert!(view.read_with(vcx, |t, _| {
        t.toasts.iter().any(|x| x.0 == "Version deleted")
    }));

    // An issue created without a description: its first text is an edit.
    let other = fx.issues[1];
    let first = version(&fx, other, 3, fx.me, born + 7_200_000, "First text\nSecond");
    view.update(vcx, |t, cx| t.mutate(vec![first], cx));
    let firsts = fx.sync.read(|c| description_versions(&c.pool, other));
    assert_eq!(firsts.len(), 1);
    assert_eq!((firsts[0].added, firsts[0].removed), (2, 0));
}
