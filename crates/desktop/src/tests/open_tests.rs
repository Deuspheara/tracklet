//! Outside requests on `TestAppContext`: `tracklet://` URLs, invitation confirmation, system
//! notification delivery and clicks (on gpui's test platform, which never touches the OS).
use super::*;
use crate::app::{OFFLINE_LIMIT, Overlay};
use crate::services::notify::{Banner, Channel, KIND_MENTION, NotificationTarget};
use crate::services::open_requests::{self, OpenRequest};
use gpui::{Entity, KeyUpEvent, Keystroke, SystemNotificationResponse};
use model::richtext::{Mention, MentionKind, RichDoc};
use protocol::Op;

fn receive(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, req: OpenRequest) {
    view.update_in(vcx, |t, window, cx| t.receive_open_request(req, window, cx));
    vcx.run_until_parked();
}

fn url(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, u: &str) {
    receive(view, vcx, OpenRequest::Url(u.into()));
}

fn open_issue(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Option<Uuid> {
    view.read_with(vcx, |t, _| t.detail.as_ref().map(|d| d.id))
}

fn insert(fx: &Fixture, model: ModelKind, id: Uuid, fields: Fields) {
    fx.sync
        .with_core(|c| c.mutate_untracked(vec![Op::Insert { model, id, fields }], 0))
        .expect("insert");
}

#[gpui::test]
fn issue_links_open_the_issue(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    url(&view, vcx, "tracklet://issue/eng-2");
    assert_eq!(open_issue(&view, vcx), Some(fx.issues[1]));
    url(&view, vcx, "tracklet://issue/ENG-3");
    assert_eq!(open_issue(&view, vcx), Some(fx.issues[2]));
}

#[gpui::test]
fn malformed_links_change_nothing(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let before = view.read_with(vcx, |t, _| t.view.clone());
    for bad in [
        "tracklet://issue/ENG-2/delete",
        "tracklet://settings/members",
        "file:///etc/passwd",
        "tracklet://invite/bad%20code",
    ] {
        url(&view, vcx, bad);
    }
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, before);
        assert!(t.detail.is_none() && t.overlay == Overlay::None);
        assert!(t.nav.links.pending.is_none() && t.nav.links.invite.is_none());
    });
}

#[gpui::test]
fn a_link_waits_for_its_issue_then_gives_up(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    url(&view, vcx, "tracklet://issue/ENG-4");
    assert!(open_issue(&view, vcx).is_none());
    view.read_with(vcx, |t, _| assert!(t.nav.links.pending.is_some()));
    // The data arrives later (first sync): the waiting link opens it.
    let id = Uuid::from_u128(2000);
    let mut fields = fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, fx.issues[0])
            .unwrap()
            .fields
            .clone()
    });
    fields.insert("id".into(), Value::Id(id));
    fields.insert("number".into(), Value::Int(4));
    insert(&fx, ModelKind::Issue, id, fields);
    view.update_in(vcx, |t, window, cx| {
        t.on_data(cx);
        t.drive_open_requests(Instant::now(), window, cx);
    });
    assert_eq!(open_issue(&view, vcx), Some(id));

    url(&view, vcx, "tracklet://issue/ENG-999");
    view.update_in(vcx, |t, window, cx| {
        t.drive_open_requests(Instant::now() + OFFLINE_LIMIT, window, cx);
        assert!(t.nav.links.pending.is_none(), "given up");
        assert!(t.toasts.iter().any(|x| x.0.contains("Could not find")));
    });
    assert_eq!(open_issue(&view, vcx), Some(id), "stays where it was");
}

#[gpui::test]
fn a_draft_in_the_create_dialog_is_not_navigated_away_from(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("c");
    vcx.simulate_input("draft");
    url(&view, vcx, "tracklet://issue/ENG-2");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::Create));
    assert!(open_issue(&view, vcx).is_none());
    view.update_in(vcx, |t, window, cx| {
        t.close_overlay(window, cx);
        t.drive_open_requests(Instant::now(), window, cx);
    });
    assert_eq!(open_issue(&view, vcx), Some(fx.issues[1]));
}

fn invite_code(view: &Entity<Tracklet>, vcx: &mut VisualTestContext) -> Option<String> {
    view.read_with(vcx, |t, _| {
        t.nav.links.invite.as_ref().map(|p| p.code.clone())
    })
}

#[gpui::test]
fn an_invite_link_only_asks(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    url(&view, vcx, "tracklet://invite/inv_first");
    assert_eq!(invite_code(&view, vcx).as_deref(), Some("inv_first"));
    view.read_with(vcx, |t, _| {
        assert!(t.toasts.is_empty(), "nothing accepted yet")
    });
    // A second link cannot swap the code under the user, and keys do not reach the app behind.
    url(&view, vcx, "tracklet://invite/inv_second");
    assert_eq!(invite_code(&view, vcx).as_deref(), Some("inv_first"));
    vcx.simulate_keystrokes("c");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    vcx.simulate_keystrokes("escape");
    assert_eq!(invite_code(&view, vcx), None);
    view.read_with(vcx, |t, _| assert!(t.toasts.is_empty()));
}

#[gpui::test]
fn enter_on_the_default_button_cancels_the_invite(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    url(&view, vcx, "tracklet://invite/inv_x");
    vcx.simulate_keystrokes("enter");
    vcx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    vcx.run_until_parked();
    assert_eq!(invite_code(&view, vcx), None);
    view.read_with(vcx, |t, _| assert!(t.toasts.is_empty(), "not accepted"));
}

#[gpui::test]
fn the_clipboard_path_asks_too(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| {
        assert!(t.open_deep_link("tracklet://invite/inv_clip", window, cx));
    });
    assert_eq!(invite_code(&view, vcx).as_deref(), Some("inv_clip"));
}

#[gpui::test]
fn a_system_banner_click_opens_the_mention(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[2];
    let (team, actor) = (Uuid::from_u128(2), Uuid::from_u128(77));
    let (comment, reply, notif) = (
        Uuid::from_u128(500),
        Uuid::from_u128(501),
        Uuid::from_u128(600),
    );
    let mut body = RichDoc::from_snapshot(&[]);
    body.edit(0, 0, "@Ada look", None);
    body.mention(
        0..4,
        Mention {
            kind: MentionKind::User,
            id: fx.me,
        },
    );
    let comment_fields = |id, parent, bytes: Vec<u8>| {
        Comment {
            id,
            team_id: team,
            issue_id: issue,
            author_id: actor,
            body: LoroBytes(bytes),
            parent_id: parent,
            created_at: 1_000,
        }
        .to_fields()
    };
    let root = RichDoc::from_snapshot(&[]).snapshot();
    insert(
        &fx,
        ModelKind::Comment,
        comment,
        comment_fields(comment, None, root),
    );
    insert(
        &fx,
        ModelKind::Comment,
        reply,
        comment_fields(reply, Some(comment), body.snapshot()),
    );
    insert(
        &fx,
        ModelKind::Notification,
        notif,
        Notification {
            id: notif,
            user_id: fx.me,
            kind: KIND_MENTION,
            issue_id: Some(issue),
            actor_id: actor,
            read_at: None,
            created_at: 1_000,
        }
        .to_fields(),
    );

    let (opener, mut opens) = open_requests::channel();
    vcx.update(|_, cx| {
        cx.set_app_identity("dev.tracklet.desktop", "Tracklet");
        crate::boot::listen_notification_clicks(cx, opener);
    });
    let banner = Banner {
        title: "ENG-3 Issue 2".into(),
        body: "Bob mentioned you".into(),
        notification: notif,
        issue: Some(issue),
    };
    view.update(vcx, |t, cx| {
        t.on_data(cx);
        t.post_banner(&banner, Channel::System, cx);
    });
    let shown = vcx.cx.shown_system_notifications();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].title.as_ref(), "ENG-3 Issue 2");
    let target = NotificationTarget::from_tag(&shown[0].tag).expect("tag");
    assert_eq!(target.workspace, Uuid::from_u128(1));

    vcx.cx
        .simulate_system_notification_response(SystemNotificationResponse {
            tag: shown[0].tag.clone(),
            action_id: None,
        });
    let request = opens.try_recv().expect("click queued");
    // The thread of the mention was folded.
    view.update_in(vcx, |t, window, cx| {
        t.open_detail(fx.issues[0], window, cx);
        t.receive_open_request(request, window, cx);
        t.detail.as_mut().unwrap().collapsed.insert(comment);
        t.nav.links.reveal.as_mut().unwrap().shown = None;
        t.drive_open_requests(Instant::now(), window, cx);
        let d = t.detail.as_ref().unwrap();
        assert_eq!(d.id, issue);
        assert!(!d.collapsed.contains(&comment), "thread unfolded");
        assert_eq!(t.nav.links.reveal.unwrap().shown, Some(reply));
    });
    let read = fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Notification, notif)
            .and_then(|r| r.get("read_at").map(|v| !v.is_null()))
    });
    assert_eq!(read, Some(true), "marked read");
}

#[gpui::test]
fn a_burst_click_opens_the_inbox(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    receive(
        &view,
        vcx,
        OpenRequest::Notification(NotificationTarget {
            workspace: Uuid::from_u128(1),
            notification: Uuid::from_u128(9),
            issue: None,
        }),
    );
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Inbox));
}

/// `count` comments on `issue` by someone else, tall enough to push the first ones off screen;
/// the one at `mention` names me.
fn long_thread(fx: &Fixture, issue: Uuid, count: u128, mention: Option<u128>) -> Vec<Uuid> {
    (0..count)
        .map(|n| {
            let id = Uuid::from_u128(7_000 + n);
            let row = Comment {
                id,
                team_id: Uuid::from_u128(2),
                issue_id: issue,
                author_id: Uuid::from_u128(77),
                body: LoroBytes(match mention {
                    Some(m) if m == n => {
                        let mut doc = RichDoc::from_snapshot(&[]);
                        doc.edit(0, 0, "@Ada look\ntwo\nthree", None);
                        let me = Mention {
                            kind: MentionKind::User,
                            id: fx.me,
                        };
                        doc.mention(0..4, me);
                        doc.snapshot()
                    }
                    _ => model::richtext::from_plain("one\ntwo\nthree"),
                }),
                parent_id: None,
                created_at: 1_000 + n as i64,
            };
            insert(fx, ModelKind::Comment, id, row.to_fields());
            id
        })
        .collect()
}

/// Draw until the reveal scroll has settled, then check the card sits near the top of the feed.
fn assert_revealed(view: &Entity<Tracklet>, vcx: &mut VisualTestContext, comment: Uuid) {
    for _ in 0..8 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    let (card, feed) = vcx.update(|_, cx| {
        let t = view.read(cx);
        let feed = match &t.detail {
            Some(d) => d.scroll.bounds(),
            None => t.inbox_ui.preview_scroll.bounds(),
        };
        let card = ui::bounds_of(cx, &format!("comment-{comment}")).expect("card drawn");
        (card, feed)
    });
    assert!(
        card.top() >= feed.top() && card.bottom() <= feed.bottom(),
        "card {card:?} outside feed {feed:?}"
    );
    assert!(
        card.top() - feed.top() < gpui::px(40.),
        "card {card:?} is not at the top of {feed:?}"
    );
}

#[gpui::test]
fn a_comment_link_scrolls_to_that_comment(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let comments = long_thread(&fx, fx.issues[1], 30, None);
    view.update(vcx, |t, cx| t.on_data(cx));
    // In the middle of the feed: neither the top nor the bottom would show it.
    let wanted = comments[12];
    let link = format!("tracklet://issue/ENG-2#comment-{wanted}");
    url(&view, vcx, &link);
    assert_eq!(open_issue(&view, vcx), Some(fx.issues[1]));
    assert_revealed(&view, vcx, wanted);
    // The user's own scrolling is left alone afterwards.
    view.update(vcx, |t, _| {
        t.detail
            .as_ref()
            .unwrap()
            .scroll
            .set_offset(Default::default())
    });
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().unwrap().scroll.offset().y, gpui::px(0.))
    });
    // The same link pasted again goes back to it.
    view.update_in(vcx, |t, window, cx| {
        assert!(t.open_deep_link(&link, window, cx))
    });
    assert_revealed(&view, vcx, wanted);
}

#[gpui::test]
fn a_mention_scrolls_the_inbox_preview_and_the_opened_issue(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[2];
    let comments = long_thread(&fx, issue, 30, Some(9));
    let wanted = comments[9];
    let notif = Uuid::from_u128(601);
    let row = Notification {
        id: notif,
        user_id: fx.me,
        kind: KIND_MENTION,
        issue_id: Some(issue),
        actor_id: Uuid::from_u128(77),
        read_at: None,
        // Written right after the tenth comment: that is the one it announces.
        created_at: 1_009,
    };
    insert(&fx, ModelKind::Notification, notif, row.to_fields());
    view.update_in(vcx, |t, window, cx| {
        t.on_data(cx);
        t.set_view(View::Inbox, window, cx);
        t.select_notification(notif, cx);
    });
    assert_revealed(&view, vcx, wanted);
    vcx.simulate_keystrokes("enter");
    assert_eq!(open_issue(&view, vcx), Some(issue));
    assert_revealed(&view, vcx, wanted);
}
