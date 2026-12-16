//! Requests from outside the window (OS `tracklet://` URLs, notification clicks): wait until the
//! data holds the target, go there, reveal the comment, and ask before accepting an invitation.
//!
//! Owns: `impl Tracklet` methods `receive_open_request`, `drive_open_requests`, `reveal`,
//! `reveal_notified`, `prompt_invite`, `confirm_invite`, `dismiss_invite`. Entry points: the window
//! root (`root/external.rs`) and its 500 ms tick; the inbox selection (`reveal_notified`).
//! Depends on: `links.rs` (resolution, navigation), `inbox.rs` (mark read).
//! The scroll itself is done by the comment's card (`screens/shared/comment_anchor.rs`).
//! Invariant: an outside request only navigates, or asks; it never changes shared data by itself
//! (marking a clicked notification read excepted).
use crate::app::{
    CommentScroll, Destination, InvitePrompt, OpenTarget, Overlay, PendingOpen, REVEAL_LIMIT,
    RevealComment, RevealSource, Step, Tracklet, next_step,
};
use crate::data::View;
use crate::i18n;
use crate::services::deep_link::{self, DeepLink};
use crate::services::notify::{
    CommentCandidate, KIND_COMMENT, KIND_MENTION, NotificationTarget, comment_for,
};
use crate::services::open_requests::OpenRequest;
use gpui::{Context, Window};
use model::richtext::{self, MentionKind};
use model::{ModelKind, Value};
use sync_client::Conn;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// Take one untrusted request. A newer navigation replaces one still waiting.
    pub fn receive_open_request(
        &mut self,
        req: OpenRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut comment = None;
        let target = match req {
            OpenRequest::Notification(t) => Some(OpenTarget::Notification(t)),
            OpenRequest::Compose => {
                // What is being written stays as it is.
                if self.create.is_none() {
                    self.open_create(None, window, cx);
                }
                None
            }
            OpenRequest::Url(url) => match deep_link::parse(&url) {
                Some(DeepLink::Invite(code)) => {
                    self.prompt_invite(code, cx);
                    None
                }
                Some(DeepLink::SignIn(_) | DeepLink::SignInGrant(_)) => {
                    self.refuse_sign_in_link(cx);
                    None
                }
                Some(link) => {
                    comment = deep_link::comment_of(&url);
                    Some(OpenTarget::Link(link))
                }
                None => {
                    self.toast_now(i18n::t(i18n::MAC_APP_THAT_IS_NOT_ATRACKLET_LINK));
                    cx.notify();
                    None
                }
            },
        };
        if let Some(target) = target {
            self.nav.links.pending = Some(PendingOpen {
                target,
                comment,
                since: Instant::now(),
            });
        }
        self.drive_open_requests(Instant::now(), window, cx);
    }

    /// Advance whatever is waiting for data.
    pub fn drive_open_requests(
        &mut self,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drive_pending_open(now, window, cx);
        self.drive_reveal(now, cx);
    }

    fn drive_pending_open(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        // Never navigate away under a draft in the create dialog or under the invitation prompt.
        if self.overlay == Overlay::Create || self.nav.links.invite.is_some() {
            return;
        }
        let Some(p) = self.nav.links.pending.clone() else {
            return;
        };
        let found = match &p.target {
            OpenTarget::Link(l) => self.find_link_target(l),
            OpenTarget::Notification(t) => self.find_notification_target(*t),
        };
        let current = self.sync.status().conn == Some(Conn::Live);
        match next_step(
            found.is_some(),
            current,
            now.saturating_duration_since(p.since),
        ) {
            Step::Wait => {}
            Step::GiveUp => {
                self.nav.links.pending = None;
                self.toast_now(i18n::t(i18n::MAC_APP_COULD_NOT_FIND_WHAT_THAT_LINK));
                cx.notify();
            }
            Step::Open => {
                self.nav.links.pending = None;
                let Some(destination) = found else { return };
                if self.overlay != Overlay::None {
                    self.close_overlay(window, cx);
                }
                self.open_destination(destination.clone(), window, cx);
                let source = match p.target {
                    OpenTarget::Notification(t) => {
                        self.mark_read(t.notification, cx);
                        Some(RevealSource::Notification(t.notification))
                    }
                    OpenTarget::Link(_) => p.comment.map(RevealSource::Comment),
                };
                if let (Destination::Issue(issue), Some(source)) = (destination, source) {
                    self.nav.links.reveal = Some(RevealComment {
                        issue,
                        source,
                        since: now,
                        shown: None,
                    });
                }
                cx.notify();
            }
        }
    }

    fn find_notification_target(&self, t: NotificationTarget) -> Option<Destination> {
        let Some(issue) = t.issue else {
            return Some(Destination::Page(View::Inbox));
        };
        self.sync
            .read(|c| c.pool.get(ModelKind::Issue, issue).map(|r| r.id))
            .map(Destination::Issue)
    }

    /// Show a comment of `issue` (open in the detail or previewed in the inbox) once loaded.
    pub(crate) fn reveal(&mut self, issue: Uuid, source: RevealSource, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.nav.links.reveal = Some(RevealComment {
            issue,
            source,
            since: now,
            shown: None,
        });
        self.drive_reveal(now, cx);
    }

    /// `reveal` the comment notification `notification` is about, if it is about one.
    pub(crate) fn reveal_notified(
        &mut self,
        notification: Uuid,
        issue: Uuid,
        cx: &mut Context<Self>,
    ) {
        self.reveal(issue, RevealSource::Notification(notification), cx);
    }

    /// The comment asked for, from what is loaded: `(comment, thread root)`.
    fn wanted_comment(&self, r: RevealComment) -> Option<(Uuid, Uuid)> {
        let me = self.me;
        self.sync.read(|c| {
            let of_issue: Vec<_> = c
                .pool
                .by_index(ModelKind::Comment, "issue_id", r.issue)
                .collect();
            let found = match r.source {
                RevealSource::Comment(id) => of_issue.iter().find(|x| x.id == id)?.id,
                RevealSource::Notification(id) => {
                    let n = c.pool.get(ModelKind::Notification, id)?;
                    let kind = n.int("kind");
                    if let Some(news) = crate::data::reaction_news(&c.pool, me, n) {
                        news.comment?
                    } else if kind != KIND_COMMENT && kind != KIND_MENTION {
                        return None;
                    } else {
                        let candidates: Vec<CommentCandidate> = of_issue
                            .iter()
                            .map(|x| CommentCandidate {
                                id: x.id,
                                author: x.id_field("author_id").unwrap_or_default(),
                                created_at: x.int("created_at"),
                                mentions_me: matches!(x.get("body"), Some(Value::Bytes(b))
                                if richtext::mentions(b)
                                    .iter()
                                    .any(|m| m.kind == MentionKind::User && m.id == me)),
                            })
                            .collect();
                        comment_for(
                            &candidates,
                            n.id_field("actor_id")?,
                            n.int("created_at"),
                            kind == KIND_MENTION,
                        )?
                    }
                }
            };
            let parent = |id: Uuid| {
                of_issue
                    .iter()
                    .find(|x| x.id == id)
                    .and_then(|x| x.id_field("parent_id"))
            };
            // Threads are shallow; the bound guards against a cycle in bad data.
            let mut root = found;
            for _ in 0..16 {
                match parent(root) {
                    Some(p) => root = p,
                    None => break,
                }
            }
            Some((found, root))
        })
    }

    fn drive_reveal(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(r) = self.nav.links.reveal else {
            return;
        };
        let showing = self.reaction_issue() == Some(r.issue);
        if !showing || now.saturating_duration_since(r.since) >= REVEAL_LIMIT {
            self.nav.links.reveal = None;
            return;
        }
        let Some((comment, root)) = self.wanted_comment(r) else {
            return;
        };
        if r.shown == Some(comment) {
            return;
        }
        if let Some(d) = &mut self.detail {
            d.collapsed.remove(&root);
        }
        self.nav.links.scroll = Some(CommentScroll::new(comment));
        self.nav.links.reveal = Some(RevealComment {
            shown: Some(comment),
            ..r
        });
        cx.notify();
    }

    /// Ask before joining. A prompt already on screen is never swapped for another code.
    pub fn prompt_invite(&mut self, code: String, cx: &mut Context<Self>) {
        if self.nav.links.invite.is_none() {
            self.nav.links.invite = Some(InvitePrompt {
                code,
                cancel: cx.focus_handle().tab_stop(true),
                focus_pending: true,
            });
            cx.notify();
        }
    }

    /// The user accepted the invitation shown in the prompt.
    pub fn confirm_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.nav.links.invite.take() {
            window.focus(&self.focus, cx);
            self.accept_invitation(p.code, cx);
        }
    }

    /// Close the prompt; the invitation stays pending on the server.
    pub fn dismiss_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav.links.invite.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }
}
