//! Native + in-app notifications for new unread Notification rows arriving via sync.
//!
//! Policy (pure, unit-tested) lives in [`decide`]; delivery in `deliver`. From the app bundle,
//! banners go through `UNUserNotificationCenter` (gpui's system notifications) and a click opens
//! the issue named by the [`NotificationTarget`] in the tag; the unbundled binary falls back to
//! `osascript` (no click), because the notification center aborts a process without a bundle.
//! See `docs/adr/0018-macos-bundle.md`.
//!
//! Owns: re-exports of `decide` (pure policy), `deliver` (banners, `Tracklet::notify_arrivals`)
//! and `target` (click targets).
//! Not allowed: policy in `deliver`, I/O in `decide` or `target`.
mod decide;
mod deliver;
mod target;

#[allow(unused_imports)]
pub use decide::*;
#[allow(unused_imports)]
pub use deliver::*;
#[allow(unused_imports)]
pub use target::*;
