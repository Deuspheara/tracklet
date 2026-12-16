//! Links and notification clicks at the window root: kept while signing in or connecting, then
//! handed to the app; a click on another workspace's notification switches to it first. An account
//! without a workspace gets an invitation link in the Join form, which it confirms there; the
//! sign-in screens ask to sign in first, and show an emailed sign-in link for confirmation.
//!
//! Owns: `OpenQueue`, `Root::open_external`, `Root::deliver_open_requests`, `Root::offer_invite`,
//! `Root::offer_sign_in`, `Root::offer_grant`.
//! Entry points: `boot::forward_open_requests`, `session` (once the app is ready), `Root::new`
//! (each change of the sign-in screens).
//! Not allowed: parsing links or navigating (that is `Tracklet::receive_open_request`).
use super::{Root, stage::Stage};
use crate::i18n;
use crate::services::deep_link::{self, DeepLink};
use crate::services::open_requests::OpenRequest;
use gpui::{Context, Window};
use std::collections::VecDeque;
use uuid::Uuid;
use web_time::Instant;

/// Most requests kept while the app is not ready (the oldest are dropped).
const MAX_QUEUED: usize = 8;

/// A queued request and whether a workspace switch was already tried for it.
#[derive(Debug)]
struct Queued {
    request: OpenRequest,
    switched: bool,
}

/// Requests waiting for a ready app.
#[derive(Default)]
pub(super) struct OpenQueue(VecDeque<Queued>);

impl OpenQueue {
    fn push(&mut self, request: OpenRequest) {
        if self.0.len() == MAX_QUEUED {
            self.0.pop_front();
        }
        self.0.push_back(Queued {
            request,
            switched: false,
        });
    }

    /// Position, code and normalised link of every waiting invitation, oldest first.
    fn invites(&self) -> impl Iterator<Item = (usize, String, String)> {
        self.0.iter().enumerate().filter_map(|(at, q)| {
            let OpenRequest::Url(url) = &q.request else {
                return None;
            };
            match deep_link::parse(url)? {
                DeepLink::Invite(code) => {
                    let link = deep_link::format_link(&DeepLink::Invite(code.clone()));
                    Some((at, code, link))
                }
                _ => None,
            }
        })
    }

    /// Remove every waiting sign-in link and return the newest one's token.
    fn take_sign_in(&mut self) -> Option<String> {
        let mut newest = None;
        self.0.retain(|q| match &q.request {
            OpenRequest::Url(url) => match deep_link::parse(url) {
                Some(DeepLink::SignIn(token)) => {
                    newest = Some(token);
                    false
                }
                _ => true,
            },
            OpenRequest::Notification(_) | OpenRequest::Compose => true,
        });
        newest
    }

    /// Remove every waiting browser sign-in code and return the newest one.
    fn take_grant(&mut self) -> Option<String> {
        let mut newest = None;
        self.0.retain(|q| match &q.request {
            OpenRequest::Url(url) => match deep_link::parse(url) {
                Some(DeepLink::SignInGrant(code)) => {
                    newest = Some(code);
                    false
                }
                _ => true,
            },
            OpenRequest::Notification(_) | OpenRequest::Compose => true,
        });
        newest
    }

    /// Forget everything waiting (signing out).
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Drop the waiting links of an invitation that has just been accepted by hand.
    pub(super) fn discard_invite(&mut self, code: &str) {
        let gone: Vec<usize> = self
            .invites()
            .filter(|(_, c, _)| c == code)
            .map(|(at, ..)| at)
            .collect();
        for at in gone.into_iter().rev() {
            self.0.remove(at);
        }
    }
}

#[derive(Debug, PartialEq)]
enum Route {
    Deliver,
    /// Reconnect to this workspace, then deliver.
    Switch(Uuid),
    /// The workspace cannot be reached with this account.
    Refuse,
}

/// `members`: the workspaces of the account, empty while unknown.
fn route(q: &Queued, current: Uuid, members: &[Uuid]) -> Route {
    match &q.request {
        OpenRequest::Notification(t) if t.workspace != current => {
            if q.switched || (!members.is_empty() && !members.contains(&t.workspace)) {
                Route::Refuse
            } else {
                Route::Switch(t.workspace)
            }
        }
        _ => Route::Deliver,
    }
}

impl Root {
    /// Files dropped on the page, for the app when it is showing.
    #[cfg(target_family = "wasm")]
    pub fn files_dropped(
        &mut self,
        files: Vec<crate::platform::PickedFile>,
        cx: &mut Context<Self>,
    ) {
        if let Stage::Ready(app) = &self.stage {
            app.update(cx, |t, cx| t.files_dropped(files, cx));
        }
    }

    /// A request from the OS (untrusted) or from a notification click.
    pub fn open_external(
        &mut self,
        request: OpenRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opens.push(request);
        self.deliver_open_requests(window, cx);
    }

    /// A waiting sign-in link goes to the sign-in screens, which ask before using it.
    fn offer_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(token) = self.opens.take_sign_in() {
            self.auth
                .update(cx, |a, cx| a.offer_sign_in(token, window, cx));
        }
    }

    /// The browser came back: the sign-in screen waiting for it takes the code.
    fn offer_grant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(code) = self.opens.take_grant() {
            self.auth
                .update(cx, |a, cx| a.offer_grant(code, window, cx));
        }
    }

    /// Show a waiting invitation to the sign-in screens: the Join form of an account without a
    /// workspace takes it (the user confirms by joining), the others ask to sign in first.
    pub(super) fn offer_invite(&mut self, cx: &mut Context<Self>) {
        let Some((at, _, link)) = self.opens.invites().next() else {
            return;
        };
        if self.auth.update(cx, |a, cx| a.offer_invite(&link, cx)) {
            self.opens.0.remove(at);
        }
    }

    /// Hand the queue to the app, if there is one.
    pub(super) fn deliver_open_requests(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = match &self.stage {
            Stage::Ready(app) => app,
            Stage::Login => {
                self.offer_grant(window, cx);
                self.offer_sign_in(window, cx);
                return self.offer_invite(cx);
            }
            Stage::Connecting => return,
        };
        let app = app.clone();
        while let Some(mut q) = self.opens.0.pop_front() {
            let (current, members) = {
                let a = app.read(cx);
                let members: Vec<Uuid> = a.nav.workspaces.iter().map(|w| w.id).collect();
                (a.workspace_id(), members)
            };
            match route(&q, current, &members) {
                Route::Deliver => {
                    if matches!(&q.request, OpenRequest::Url(u) if u.starts_with("tracklet://invite/"))
                    {
                        crate::platform::forget_invite();
                    }
                    app.update(cx, |a, cx| a.receive_open_request(q.request, window, cx))
                }
                Route::Switch(ws) => {
                    q.switched = true;
                    self.opens.0.push_front(q);
                    app.update(cx, |a, cx| a.switch_workspace(ws, cx));
                    // The queue is delivered again once the new workspace is ready.
                    break;
                }
                Route::Refuse => app.update(cx, |a, cx| {
                    a.toasts.push((
                        i18n::t(i18n::MAC_MENU_THAT_NOTIFICATION_BELONGS_TO_AWORKSPACE).into(),
                        Instant::now(),
                    ));
                    cx.notify();
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::notify::NotificationTarget;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn click(workspace: Uuid, switched: bool) -> Queued {
        Queued {
            request: OpenRequest::Notification(NotificationTarget {
                workspace,
                notification: id(9),
                issue: None,
            }),
            switched,
        }
    }

    #[test]
    fn other_workspaces_are_switched_to_once() {
        let members = [id(1), id(2)];
        assert_eq!(route(&click(id(1), false), id(1), &members), Route::Deliver);
        assert_eq!(
            route(&click(id(2), false), id(1), &members),
            Route::Switch(id(2))
        );
        assert_eq!(
            route(&click(id(2), false), id(1), &[]),
            Route::Switch(id(2))
        );
        assert_eq!(route(&click(id(2), true), id(1), &members), Route::Refuse);
        assert_eq!(route(&click(id(3), false), id(1), &members), Route::Refuse);
    }

    #[test]
    fn urls_never_switch_workspaces() {
        let q = Queued {
            request: OpenRequest::Url("tracklet://team/ENG".into()),
            switched: false,
        };
        assert_eq!(route(&q, id(1), &[id(1)]), Route::Deliver);
    }

    #[test]
    fn invitations_are_found_and_discarded_by_code() {
        let mut q = OpenQueue::default();
        q.push(OpenRequest::Url("tracklet://issue/ENG-1".into()));
        q.push(OpenRequest::Url(" tracklet://invite/inv_abc/ ".into()));
        q.push(OpenRequest::Url("tracklet://invite/inv_other".into()));
        q.push(OpenRequest::Url("tracklet://invite/inv_abc".into()));
        let first = q.invites().next().unwrap();
        assert_eq!(
            first,
            (1, "inv_abc".into(), "tracklet://invite/inv_abc".into())
        );
        q.discard_invite("inv_abc");
        let left: Vec<_> = q.invites().map(|i| i.1).collect();
        assert_eq!(left, ["inv_other"]);
        assert_eq!(q.0.len(), 2);
    }

    #[test]
    fn sign_in_links_are_taken_newest_first_and_leave_the_rest() {
        let mut q = OpenQueue::default();
        q.push(OpenRequest::Url("tracklet://auth/ml_old".into()));
        q.push(OpenRequest::Url("tracklet://issue/ENG-1".into()));
        q.push(OpenRequest::Url("tracklet://auth/ml_new".into()));
        assert_eq!(q.take_sign_in().as_deref(), Some("ml_new"));
        assert_eq!(q.take_sign_in(), None);
        assert_eq!(q.0.len(), 1);
    }

    #[test]
    fn the_queue_is_bounded() {
        let mut q = OpenQueue::default();
        for i in 0..MAX_QUEUED + 3 {
            q.push(OpenRequest::Url(i.to_string()));
        }
        assert_eq!(q.0.len(), MAX_QUEUED);
        assert_eq!(q.0[0].request, OpenRequest::Url("3".into()));
    }
}
