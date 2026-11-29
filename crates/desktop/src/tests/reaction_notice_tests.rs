//! Reaction notifications in the app: the inbox lists them, a click shows the comment reacted to,
//! new reactions bring an archived one back, the alert switch is clickable, and a team move keeps
//! my reactions with the issue.
use super::*;
use gpui::Modifiers;
use protocol::Op;

const BOB: Uuid = Uuid::from_u128(901);

/// Click the middle of the element probed as `key`.
fn click(key: &str, vcx: &mut VisualTestContext) {
    ui::force_probes();
    // Probe bounds are recorded while painting: draw again before aiming.
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    let at = vcx
        .update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("no element {key}"))
        .center();
    vcx.simulate_click(at, Modifiers::default());
    vcx.run_until_parked();
}

fn insert<E: model::Entity>(model: ModelKind, e: E) -> Op {
    Op::Insert {
        model,
        id: e.id(),
        fields: e.to_fields(),
    }
}

/// A comment of mine on `issue` with Bob's 🎉 on it, and the notification the server writes.
fn reacted(
    view: &gpui::Entity<Tracklet>,
    issue: Uuid,
    vcx: &mut VisualTestContext,
) -> (Uuid, Uuid) {
    view.update(vcx, |t, cx| {
        let body = model::richtext::from_plain("ship it");
        let comment = t.add_comment_body(issue, body, None, cx).unwrap();
        let team = t
            .sync
            .read(|c| {
                c.pool
                    .get(ModelKind::Issue, issue)
                    .unwrap()
                    .id_field("team_id")
            })
            .unwrap();
        let notice = reaction_notification_id(t.me, issue, Some(comment));
        let now = sync_client::runtime::now_ms();
        let ops = vec![
            insert(
                ModelKind::User,
                User {
                    id: BOB,
                    name: "Bob".into(),
                    email: "b@x.com".into(),
                    color: "#000".into(),
                    kind: 0,
                    created_at: 0,
                },
            ),
            insert(
                ModelKind::Reaction,
                Reaction {
                    id: reaction_id(BOB, issue, Some(comment), "🎉"),
                    team_id: team,
                    issue_id: issue,
                    comment_id: Some(comment),
                    user_id: BOB,
                    emoji: "🎉".into(),
                    created_at: now,
                },
            ),
            insert(
                ModelKind::Notification,
                Notification {
                    id: notice,
                    user_id: t.me,
                    kind: NOTIFICATION_REACTION,
                    issue_id: Some(issue),
                    actor_id: BOB,
                    read_at: None,
                    created_at: now,
                },
            ),
        ];
        t.mutate(ops, cx);
        (comment, notice)
    })
}

#[gpui::test]
fn a_reaction_notification_opens_on_its_comment(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[1];
    let (comment, notice) = reacted(&view, issue, vcx);
    view.update_in(vcx, |t, window, cx| t.set_view(View::Inbox, window, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox, vec![notice]);
        let line = t.sync.read(|c| {
            let n = c.pool.get(ModelKind::Notification, notice).unwrap();
            let news = crate::data::reaction_news(&c.pool, t.me, n).unwrap();
            assert_eq!(news.comment, Some(comment));
            news.headline(|u| t.lookup.user_name(u))
        });
        assert_eq!(line, "Bob reacted 🎉 to your comment");
    });
    click("inbox-row-0", vcx);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox_ui.sel, Some(notice));
        assert_eq!(
            t.nav.links.reveal.and_then(|r| r.shown),
            Some(comment),
            "the preview scrolls to the comment"
        );
    });
}

#[gpui::test]
fn newer_reactions_bring_an_archived_notification_back(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (_, notice) = reacted(&view, fx.issues[1], vcx);
    view.update_in(vcx, |t, window, cx| t.set_view(View::Inbox, window, cx));
    click("inbox-row-0", vcx);
    vcx.simulate_keystrokes("e");
    view.read_with(vcx, |t, _| assert!(t.inbox.is_empty()));
    // what the server sends when somebody else reacts: unarchived and unread again
    view.update(vcx, |t, cx| {
        let set = |model, id, field: &str| {
            let mut f = Fields::new();
            f.insert(field.into(), Value::Null);
            Op::Update {
                model,
                id,
                fields: f,
            }
        };
        let state = notification_state_id(notice);
        t.mutate(
            vec![
                set(ModelKind::NotificationState, state, "archived_at"),
                set(ModelKind::Notification, notice, "read_at"),
            ],
            cx,
        );
    });
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert_eq!(t.inbox, vec![notice]));
}

#[gpui::test]
fn the_reaction_alert_switch_is_stored(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(
            View::Settings(crate::data::SettingsPage::Notifications),
            window,
            cx,
        )
    });
    view.read_with(vcx, |t, _| {
        assert!(t.settings.prefs.notif_on("notify_reaction"))
    });
    click("switch-notify_reaction", vcx);
    view.read_with(vcx, |t, _| {
        let policy = crate::services::notify::Policy::from_prefs(&t.settings.prefs);
        assert_eq!(policy.kinds, [true, true, true, true, false]);
    });
}

#[gpui::test]
fn a_team_move_keeps_my_reactions_and_undo_returns_them(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[1];
    let other = Uuid::from_u128(950);
    view.update(vcx, |t, cx| {
        t.toggle_reaction(issue, None, "👍", cx);
        let team = Team {
            id: other,
            name: "Design".into(),
            key: "DES".into(),
            created_at: 0,
        };
        let state = WorkflowState {
            id: Uuid::from_u128(951),
            team_id: other,
            name: "Todo".into(),
            kind: STATE_TODO,
            position: "a0".into(),
            color: "#888888".into(),
        };
        t.mutate(
            vec![
                insert(ModelKind::Team, team),
                insert(ModelKind::WorkflowState, state),
            ],
            cx,
        );
    });
    vcx.run_until_parked();
    let on = |issue: Uuid| {
        fx.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Reaction, "issue_id", issue)
                .count()
        })
    };
    let moved = view
        .update(vcx, |t, cx| t.move_issue_to_team(issue, other, cx))
        .expect("moved");
    assert_eq!((on(issue), on(moved)), (0, 1));
    view.update(vcx, |t, cx| t.undo(cx));
    vcx.run_until_parked();
    assert_eq!((on(issue), on(moved)), (1, 0));
}
