//! Notification policy: which arrivals fire, as pure functions of prefs, focus and history.
//!
//! Owns: `Arrival`, `Policy`, `Decision`, `Banner`, `decide`, the kind constants. No I/O.
//! A banner remembers which notification and issue it is about, so a click can open them.
use crate::screens::settings::Prefs;
use std::collections::HashSet;
use uuid::Uuid;

/// Notification kind: assigned to you.
pub const KIND_ASSIGNED: i64 = 0;
/// Notification kind: mentioned.
pub const KIND_MENTION: i64 = 1;
/// Notification kind: status change.
pub const KIND_STATUS: i64 = 2;
/// Notification kind: new comment.
pub const KIND_COMMENT: i64 = 3;
/// Notification kind: reactions on my issue or comment.
pub const KIND_REACTION: i64 = model::NOTIFICATION_REACTION;

/// Arrivals older than this are history (bootstrap / reconnect), not news.
pub const FRESH_MS: i64 = 120_000;

/// (pref key, default) of the per-kind switches. Master switch is the existing `desktop` key.
pub const KIND_KEYS: [(i64, &str); 5] = [
    (KIND_ASSIGNED, "notify_assigned"),
    (KIND_MENTION, "notify_mention"),
    (KIND_STATUS, "notify_status"),
    (KIND_COMMENT, "notify_comment"),
    (KIND_REACTION, "notify_reaction"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Arrival {
    pub id: Uuid,
    pub kind: i64,
    pub unread: bool,
    pub created_at: i64,
    /// The issue the notification is about, if any.
    pub issue: Option<Uuid>,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub title: String,
    pub body: String,
    /// The (first) notification behind the banner.
    pub notification: Uuid,
    /// What a click opens: the issue all arrivals share, else `None` (the inbox).
    pub issue: Option<Uuid>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decision {
    /// Native banner (app not focused, `desktop` switch on).
    pub native: Option<Banner>,
    /// In-app toast text (app focused).
    pub toast: Option<String>,
    /// Notifications considered (marked seen whether or not they fire).
    pub seen: Vec<Uuid>,
}

/// Snapshot of what the policy needs from the prefs.
#[derive(Clone, Debug)]
pub struct Policy {
    pub desktop: bool,
    pub kinds: [bool; 5],
    pub dnd: bool,
    pub dnd_until: i64,
}

impl Policy {
    /// Snapshot the notification prefs into a policy.
    pub fn from_prefs(p: &Prefs) -> Policy {
        let mut kinds = [true; 5];
        for (i, (_, key)) in KIND_KEYS.iter().enumerate() {
            kinds[i] = p.notif.get(*key).copied().unwrap_or(true);
        }
        Policy {
            desktop: p.notif_on("desktop"),
            kinds,
            dnd: p.notif.get("dnd").copied().unwrap_or(false),
            dnd_until: p.dnd_until,
        }
    }
    fn kind_on(&self, kind: i64) -> bool {
        KIND_KEYS
            .iter()
            .position(|(k, _)| *k == kind)
            .is_some_and(|i| self.kinds[i])
    }
    fn quiet(&self, now: i64) -> bool {
        self.dnd || self.dnd_until > now
    }
}

/// Which arrivals fire, given prefs, focus and what was already seen. Bursts coalesce into one
/// banner / toast.
pub fn decide(
    arrivals: &[Arrival],
    policy: &Policy,
    now: i64,
    focused: bool,
    seen: &HashSet<Uuid>,
) -> Decision {
    let mut d = Decision::default();
    let mut fire: Vec<&Arrival> = vec![];
    for a in arrivals {
        if seen.contains(&a.id) {
            continue;
        }
        d.seen.push(a.id);
        if a.unread
            && now - a.created_at <= FRESH_MS
            && policy.kind_on(a.kind)
            && !policy.quiet(now)
        {
            fire.push(a);
        }
    }
    if fire.is_empty() {
        return d;
    }
    let banner = if fire.len() == 1 {
        Banner {
            title: fire[0].title.clone(),
            body: fire[0].body.clone(),
            notification: fire[0].id,
            issue: fire[0].issue,
        }
    } else {
        Banner {
            title: format!("{} new notifications", fire.len()),
            body: fire
                .iter()
                .take(3)
                .map(|a| a.title.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            notification: fire[0].id,
            issue: fire[0]
                .issue
                .filter(|i| fire.iter().all(|a| a.issue == Some(*i))),
        }
    };
    if focused {
        d.toast = Some(if fire.len() == 1 {
            format!("{}: {}", banner.title, banner.body)
        } else {
            banner.title
        });
    } else if policy.desktop {
        d.native = Some(banner);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::notify::suppressed;

    fn arr(n: u128, kind: i64, age: i64) -> Arrival {
        Arrival {
            id: Uuid::from_u128(n),
            kind,
            unread: true,
            created_at: 1_000_000 - age,
            issue: Some(Uuid::from_u128(n + 100)),
            title: format!("TRK-{n} Thing"),
            body: "Ada assigned you".into(),
        }
    }
    fn pol() -> Policy {
        Policy {
            desktop: true,
            kinds: [true; 5],
            dnd: false,
            dnd_until: 0,
        }
    }
    const NOW: i64 = 1_000_000;

    #[test]
    fn unfocused_fires_native_only() {
        let d = decide(&[arr(1, 0, 0)], &pol(), NOW, false, &HashSet::new());
        assert!(d.native.is_some() && d.toast.is_none());
    }

    #[test]
    fn focused_toasts_instead() {
        let d = decide(&[arr(1, 1, 0)], &pol(), NOW, true, &HashSet::new());
        assert!(d.native.is_none() && d.toast.is_some());
    }

    #[test]
    fn desktop_switch_off_blocks_native_not_toast() {
        let mut p = pol();
        p.desktop = false;
        assert!(
            decide(&[arr(1, 0, 0)], &p, NOW, false, &HashSet::new())
                .native
                .is_none()
        );
        assert!(
            decide(&[arr(1, 0, 0)], &p, NOW, true, &HashSet::new())
                .toast
                .is_some()
        );
    }

    #[test]
    fn per_kind_prefs() {
        let mut p = pol();
        p.kinds[2] = false; // status off
        let d = decide(
            &[arr(1, 2, 0), arr(2, 3, 0)],
            &p,
            NOW,
            false,
            &HashSet::new(),
        );
        assert_eq!(d.native.unwrap().title, "TRK-2 Thing");
        assert_eq!(d.seen.len(), 2);
    }

    #[test]
    fn unknown_kinds_never_fire() {
        // reminder (4) and completed (5) are not push kinds
        let d = decide(
            &[arr(1, 4, 0), arr(2, 5, 0)],
            &pol(),
            NOW,
            false,
            &HashSet::new(),
        );
        assert!(d.native.is_none());
    }

    #[test]
    fn reactions_fire_unless_switched_off() {
        let a = [arr(1, KIND_REACTION, 0)];
        let mut p = pol();
        let fired = |p: &Policy| decide(&a, p, NOW, false, &HashSet::new()).native;
        assert!(fired(&p).is_some());
        let mut prefs = Prefs::default();
        prefs.notif.insert("notify_reaction".into(), false);
        p.kinds = Policy::from_prefs(&prefs).kinds;
        assert!(fired(&p).is_none());
    }

    #[test]
    fn dnd_and_snooze() {
        let mut p = pol();
        p.dnd = true;
        assert!(
            decide(&[arr(1, 0, 0)], &p, NOW, false, &HashSet::new())
                .native
                .is_none()
        );
        p.dnd = false;
        p.dnd_until = NOW + 1;
        assert!(
            decide(&[arr(1, 0, 0)], &p, NOW, true, &HashSet::new())
                .toast
                .is_none()
        );
        p.dnd_until = NOW;
        assert!(
            decide(&[arr(1, 0, 0)], &p, NOW, false, &HashSet::new())
                .native
                .is_some()
        );
    }

    #[test]
    fn history_and_read_do_not_fire() {
        let old = arr(1, 0, FRESH_MS + 1);
        let mut read = arr(2, 0, 0);
        read.unread = false;
        let d = decide(&[old, read], &pol(), NOW, false, &HashSet::new());
        assert!(d.native.is_none());
        assert_eq!(d.seen.len(), 2);
    }

    #[test]
    fn burst_coalesces_and_dedupes() {
        let burst: Vec<_> = (1..=5).map(|i| arr(i, 0, 0)).collect();
        let d = decide(&burst, &pol(), NOW, false, &HashSet::new());
        assert_eq!(d.native.as_ref().unwrap().title, "5 new notifications");
        let seen: HashSet<_> = d.seen.iter().copied().collect();
        assert!(decide(&burst, &pol(), NOW, false, &seen).native.is_none());
    }

    #[test]
    fn banners_remember_what_a_click_opens() {
        let open = |a: &[Arrival]| {
            let d = decide(a, &pol(), NOW, false, &HashSet::new());
            let b = d.native.unwrap();
            (b.notification, b.issue)
        };
        let mention = arr(1, KIND_MENTION, 0);
        assert_eq!(
            open(std::slice::from_ref(&mention)),
            (mention.id, mention.issue)
        );
        let mut same = arr(2, KIND_COMMENT, 0);
        same.issue = mention.issue;
        assert_eq!(open(&[mention.clone(), same]).1, mention.issue);
        assert_eq!(open(&[mention, arr(3, KIND_COMMENT, 0)]).1, None);
    }

    #[test]
    fn prefs_defaults_and_overrides() {
        let mut p = Prefs::default();
        let pol = Policy::from_prefs(&p);
        assert!(!pol.desktop && pol.kinds == [true; 5] && !pol.dnd);
        p.notif.insert("desktop".into(), true);
        p.notif.insert("notify_mention".into(), false);
        p.notif.insert("dnd".into(), true);
        let pol = Policy::from_prefs(&p);
        assert!(pol.desktop && !pol.kinds[1] && pol.dnd);
    }

    #[test]
    fn suppressed_under_test() {
        assert!(suppressed());
    }
}
