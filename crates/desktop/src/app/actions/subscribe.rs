//! Subscriptions: explicit subscribe / unsubscribe on top of the implicit set (creator, assignee, notified).
//!
//! Owns: `Subs` (overrides persisted per user in the config dir), `Tracklet::toggle_subscription`,
//! `is_subscribed`, `apply_subscription_overrides`.
//! Entry points: `toggle_subscription`, `apply_subscription_overrides` (used by the My issues Subscribed tab).
//! Not allowed: rendering. Captures and tests never touch the user's file (`services::paths`).
use crate::app::Tracklet;
use gpui::Context;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;
use web_time::Instant;

/// Explicit choices: `true` = subscribed, `false` = unsubscribed (overrides the implicit rule).
#[derive(Default)]
struct Subs(HashMap<Uuid, bool>);

fn path() -> Option<std::path::PathBuf> {
    // A frozen clock means a fixture run: nothing is kept.
    if std::env::var_os("TRACKLET_FIXED_NOW_MS").is_some() {
        return None;
    }
    // Tests and harness runs stay in their sandbox, whatever the override says.
    let sandboxed = cfg!(test) || crate::cli::harness_run();
    std::env::var_os("TRACKLET_SUBS_PATH")
        .filter(|_| !sandboxed)
        .map(Into::into)
        .or_else(|| crate::services::paths::config_root().map(|d| d.join("subscriptions.json")))
}

fn store() -> &'static Mutex<Subs> {
    static S: OnceLock<Mutex<Subs>> = OnceLock::new();
    S.get_or_init(|| {
        let map = path()
            .and_then(|p| crate::platform::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<HashMap<Uuid, bool>>(&s).ok())
            .unwrap_or_default();
        Mutex::new(Subs(map))
    })
}

fn save(s: &Subs) {
    if let Some(p) = path() {
        if let Some(d) = p.parent() {
            let _ = crate::platform::fs::create_dir_all(d);
        }
        if let Ok(j) = serde_json::to_string(&s.0) {
            let _ = crate::platform::fs::write(p, j);
        }
    }
}

/// `implicit` adjusted by the explicit choices in `overrides`.
pub(crate) fn merge_overrides(
    mut implicit: HashSet<Uuid>,
    overrides: &HashMap<Uuid, bool>,
) -> HashSet<Uuid> {
    for (id, on) in overrides {
        if *on {
            implicit.insert(*id);
        } else {
            implicit.remove(id);
        }
    }
    implicit
}

impl Tracklet {
    /// Whether I follow `id` (explicit choice first, else the implicit rule).
    pub fn is_subscribed(&self, id: Uuid) -> bool {
        if let Some(on) = store().lock().ok().and_then(|s| s.0.get(&id).copied()) {
            return on;
        }
        self.subscribed_issue_ids().contains(&id)
    }

    /// The implicit subscribed set with explicit choices applied.
    pub(crate) fn apply_subscription_overrides(&self, implicit: HashSet<Uuid>) -> HashSet<Uuid> {
        match store().lock() {
            Ok(s) => merge_overrides(implicit, &s.0),
            Err(_) => implicit,
        }
    }

    /// Subscribe if not following, else unsubscribe; refreshes the Subscribed tab.
    pub fn toggle_subscription(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        let Some(first) = ids.first().copied() else {
            return;
        };
        let on = !self.is_subscribed(first);
        if let Ok(mut s) = store().lock() {
            for id in ids {
                s.0.insert(*id, on);
            }
            save(&s);
        }
        let n = ids.len();
        self.toasts.push((
            format!(
                "{} {}",
                if on {
                    "Subscribed to"
                } else {
                    "Unsubscribed from"
                },
                if n == 1 {
                    self.identifier_of(first)
                } else {
                    format!("{n} issues")
                }
            ),
            Instant::now(),
        ));
        self.rebuild_query(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_add_and_remove_from_the_implicit_set() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let implicit: HashSet<Uuid> = [a, b].into_iter().collect();
        let ov: HashMap<Uuid, bool> = [(a, false), (c, true)].into_iter().collect();
        let got = merge_overrides(implicit, &ov);
        assert!(!got.contains(&a) && got.contains(&b) && got.contains(&c));
    }
}
