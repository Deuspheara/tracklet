//! Requests to open something, coming from outside the window: a `tracklet://` URL handed over by
//! the OS, a click on a system notification, or asking for a new issue.
//!
//! Owns: `OpenRequest`, `channel`, `Opener`. Both sources run outside gpui's update cycle, so they
//! queue here; `boot` forwards the queue to the root view.
//! Entry points: `channel`, `Opener::urls`, `Opener::notification_click`.
//! Not allowed: parsing links (see `deep_link`), app state.
use super::notify::NotificationTarget;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

/// Most URLs taken from one OS event (a hostile caller can pass any number).
pub const MAX_URLS: usize = 4;

/// Something to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenRequest {
    /// An unparsed, untrusted URL.
    Url(String),
    /// The target of a clicked system notification.
    Notification(NotificationTarget),
    /// Start writing a new issue (the global shortcut, the dock menu).
    Compose,
}

/// The sending half: cheap to clone, never blocks.
#[derive(Clone)]
pub struct Opener(UnboundedSender<OpenRequest>);

/// A new queue: the sender for OS callbacks and the receiver for the window.
pub fn channel() -> (Opener, UnboundedReceiver<OpenRequest>) {
    let (tx, rx) = unbounded();
    (Opener(tx), rx)
}

impl Opener {
    /// The OS asked the app to open these URLs.
    pub fn urls(&self, urls: Vec<String>) {
        for u in urls.into_iter().take(MAX_URLS) {
            let _ = self.0.unbounded_send(OpenRequest::Url(u));
        }
    }

    /// A new issue was asked for from outside the window.
    pub fn compose(&self) {
        let _ = self.0.unbounded_send(OpenRequest::Compose);
    }

    /// A notification with this tag was clicked; foreign or damaged tags are dropped.
    pub fn notification_click(&self, tag: &str) {
        if let Some(t) = NotificationTarget::from_tag(tag) {
            let _ = self.0.unbounded_send(OpenRequest::Notification(t));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_capped_and_foreign_tags_dropped() {
        let (tx, mut rx) = channel();
        tx.urls(
            (0..20)
                .map(|i| format!("tracklet://issue/ENG-{i}"))
                .collect(),
        );
        tx.notification_click("someone-elses-tag");
        let mut got = vec![];
        while let Ok(r) = rx.try_recv() {
            got.push(r);
        }
        assert_eq!(got.len(), MAX_URLS);
    }
}
