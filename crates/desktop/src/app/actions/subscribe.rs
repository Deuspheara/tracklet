//! Subscriptions: follow or mute an issue, on top of the implicit set (creator, assignee, notified).
//! The choice is the server's `IssueSubscription` row (TRK-194), private to its person, so every
//! device and the web agree. Builds before it kept choices in `subscriptions.json`; the first sync
//! of this build moves them over once and keeps the file as `subscriptions.migrated.json`.
//!
//! Owns: `Tracklet::toggle_subscription`, `is_subscribed`, `apply_subscription_overrides`,
//! `move_local_subscriptions`.
//! Entry points: `toggle_subscription`, `apply_subscription_overrides` (the My issues Subscribed
//! tab), `move_local_subscriptions` (each data change, until it has run).
//! Not allowed: rendering. Captures and tests never touch the user's file (`services::paths`).
use crate::app::Tracklet;
use gpui::Context;
use model::*;
use protocol::Op;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

/// The most rows sent in one transaction while moving the old file over.
const AT_ONCE: usize = 200;

/// Where builds before TRK-194 kept the choices: `{issue_id: bool}`.
fn legacy_path() -> Option<PathBuf> {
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

/// The old file's choices, if it is still there to move.
fn read_legacy(path: &Path) -> Option<HashMap<Uuid, bool>> {
    let text = crate::platform::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keep the old file aside once its choices are queued: never deleted, never read again.
fn retire_legacy(path: &Path) -> std::io::Result<()> {
    crate::platform::fs::rename(path, path.with_file_name("subscriptions.migrated.json"))
}

/// Which old choices to send: only for issues still there, and never over a choice the server
/// already holds (made on another device or the web, so newer). Sorted, for stable batches.
pub(crate) fn to_upload(
    old: &HashMap<Uuid, bool>,
    has_choice: impl Fn(Uuid) -> bool,
    has_issue: impl Fn(Uuid) -> bool,
) -> Vec<(Uuid, bool)> {
    let mut out: Vec<(Uuid, bool)> = old
        .iter()
        .filter(|(id, _)| has_issue(**id) && !has_choice(**id))
        .map(|(id, on)| (*id, *on))
        .collect();
    out.sort_unstable();
    out
}

/// `implicit` adjusted by the explicit choices in `choices`.
pub(crate) fn merge_overrides(
    mut implicit: HashSet<Uuid>,
    choices: &HashMap<Uuid, bool>,
) -> HashSet<Uuid> {
    for (id, on) in choices {
        if *on {
            implicit.insert(*id);
        } else {
            implicit.remove(id);
        }
    }
    implicit
}

/// The write that records `on` for `issue`: a change of an existing row, else a new one.
fn choice_op(me: Uuid, issue: Uuid, on: bool, exists: bool, at: i64) -> Op {
    let id = issue_subscription_id(me, issue);
    let model = ModelKind::IssueSubscription;
    if exists {
        let fields = [
            ("subscribed".to_string(), Value::Bool(on)),
            ("updated_at".to_string(), Value::Int(at)),
        ]
        .into();
        return Op::Update { model, id, fields };
    }
    let row = IssueSubscription {
        id,
        user_id: me,
        issue_id: issue,
        subscribed: on,
        updated_at: at,
    };
    Op::Insert {
        model,
        id,
        fields: row.to_fields(),
    }
}

impl Tracklet {
    /// My choices, by issue.
    fn subscription_choices(&self) -> HashMap<Uuid, bool> {
        let me = self.me;
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::IssueSubscription, "user_id", me)
                .filter_map(|r| {
                    Some((
                        r.id_field("issue_id")?,
                        r.get("subscribed") == Some(&Value::Bool(true)),
                    ))
                })
                .collect()
        })
    }

    fn subscription_choice(&self, issue: Uuid) -> Option<bool> {
        let id = issue_subscription_id(self.me, issue);
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::IssueSubscription, id)
                .map(|r| r.get("subscribed") == Some(&Value::Bool(true)))
        })
    }

    /// Whether I follow `id` (my choice first, else the implicit rule).
    pub fn is_subscribed(&self, id: Uuid) -> bool {
        self.subscription_choice(id)
            .unwrap_or_else(|| self.subscribed_issue_ids().contains(&id))
    }

    /// The implicit subscribed set with my choices applied.
    pub(crate) fn apply_subscription_overrides(&self, implicit: HashSet<Uuid>) -> HashSet<Uuid> {
        merge_overrides(implicit, &self.subscription_choices())
    }

    /// Subscribe if not following, else unsubscribe; refreshes the Subscribed tab.
    pub fn toggle_subscription(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        let Some(first) = ids.first().copied() else {
            return;
        };
        let on = !self.is_subscribed(first);
        let at = now_ms();
        let ops = ids
            .iter()
            .map(|id| {
                choice_op(
                    self.me,
                    *id,
                    on,
                    self.subscription_choice(*id).is_some(),
                    at,
                )
            })
            .collect();
        self.mutate(ops, cx);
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

    /// Once per run, after a full sync: send the choices an older build kept in this computer's
    /// file, then keep the file aside. The writes wait in the sync outbox, which outlives a quit.
    pub(crate) fn move_local_subscriptions(&mut self, cx: &mut Context<Self>) {
        static DONE: AtomicBool = AtomicBool::new(false);
        if DONE.load(Ordering::Relaxed) || !self.conn_is_synced() {
            return;
        }
        DONE.store(true, Ordering::Relaxed);
        let Some(path) = legacy_path() else {
            return;
        };
        let Some(old) = read_legacy(&path) else {
            return;
        };
        let me = self.me;
        let send = self.sync.read(|c| {
            to_upload(
                &old,
                |id| {
                    c.pool
                        .get(ModelKind::IssueSubscription, issue_subscription_id(me, id))
                        .is_some()
                },
                |id| c.pool.get(ModelKind::Issue, id).is_some(),
            )
        });
        let at = now_ms();
        for batch in send.chunks(AT_ONCE) {
            let ops = batch
                .iter()
                .map(|(id, on)| choice_op(me, *id, *on, false, at))
                .collect();
            self.mutate(ops, cx);
        }
        if let Err(e) = retire_legacy(&path) {
            tracing::warn!("could not keep the old subscriptions file aside: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_add_and_remove_from_the_implicit_set() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let implicit: HashSet<Uuid> = [a, b].into_iter().collect();
        let ov: HashMap<Uuid, bool> = [(a, false), (c, true)].into_iter().collect();
        let got = merge_overrides(implicit, &ov);
        assert!(!got.contains(&a) && got.contains(&b) && got.contains(&c));
    }

    #[test]
    fn only_old_choices_the_server_lacks_are_sent_for_issues_still_there() {
        let (kept, theirs, gone) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let muted = Uuid::from_u128(4);
        let old: HashMap<Uuid, bool> = [(kept, true), (theirs, true), (gone, true), (muted, false)]
            .into_iter()
            .collect();
        let sent = to_upload(&old, |id| id == theirs, |id| id != gone);
        assert_eq!(sent, vec![(kept, true), (muted, false)]);
    }

    #[test]
    fn a_change_of_mind_updates_and_a_first_choice_inserts() {
        let (me, issue) = (Uuid::from_u128(7), Uuid::from_u128(8));
        let id = issue_subscription_id(me, issue);
        match choice_op(me, issue, false, true, 5) {
            Op::Update {
                id: got, fields, ..
            } => {
                assert_eq!(got, id);
                assert_eq!(fields.get("subscribed"), Some(&Value::Bool(false)));
            }
            other => panic!("{other:?}"),
        }
        match choice_op(me, issue, true, false, 5) {
            Op::Insert {
                id: got, fields, ..
            } => {
                assert_eq!(got, id);
                assert_eq!(fields.get("user_id"), Some(&Value::Id(me)));
                assert_eq!(fields.get("subscribed"), Some(&Value::Bool(true)));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_old_file_is_read_then_kept_aside_not_deleted() {
        let dir = std::env::temp_dir().join(format!("tracklet-subs-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("subscriptions.json");
        let issue = Uuid::from_u128(9);
        std::fs::write(&path, format!("{{\"{issue}\":false}}")).unwrap();
        assert_eq!(
            read_legacy(&path),
            Some([(issue, false)].into_iter().collect())
        );
        retire_legacy(&path).unwrap();
        assert!(!path.exists());
        assert!(dir.join("subscriptions.migrated.json").exists());
        // Gone, it is not moved twice.
        assert_eq!(read_legacy(&path), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
