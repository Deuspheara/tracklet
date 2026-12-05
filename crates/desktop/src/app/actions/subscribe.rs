//! Subscriptions: follow or mute an issue, on top of the implicit set (creator, assignee, notified).
//! The choice is the server's `IssueSubscription` row (TRK-194), private to its person, so every
//! device and the web agree. Builds before it kept choices in `subscriptions.json`, one file for
//! every workspace on this computer. After each workspace's first full sync, this build sends the
//! choices for that workspace's issues and writes the rest back for the others; a copy of the
//! original is kept as `subscriptions.migrated.json`, and the file goes once nothing is left.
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

/// Before the file is first changed, a copy of it as it was. Never overwritten, never deleted.
fn keep_original(path: &Path) -> std::io::Result<()> {
    use crate::platform::fs;
    let backup = path.with_file_name("subscriptions.migrated.json");
    if fs::read_to_string(&backup).is_ok() {
        return Ok(());
    }
    fs::write(backup, fs::read_to_string(path)?)
}

/// Leave only `rest` in the old file, for the other workspaces; remove it once nothing is left.
fn write_back(path: &Path, rest: &HashMap<Uuid, bool>) -> std::io::Result<()> {
    if rest.is_empty() {
        return crate::platform::fs::remove_file(path);
    }
    let text = serde_json::to_string(rest).map_err(std::io::Error::other)?;
    crate::platform::fs::write(path, text)
}

/// What to do with the old choices in this workspace:
/// - a choice the server already holds wins (made on another device or the web, so newer): drop;
/// - an issue of this workspace: send (sorted, for stable batches);
/// - else the issue belongs to another workspace (or is gone): keep it in the file.
pub(crate) fn plan_move(
    old: &HashMap<Uuid, bool>,
    has_choice: impl Fn(Uuid) -> bool,
    has_issue: impl Fn(Uuid) -> bool,
) -> (Vec<(Uuid, bool)>, HashMap<Uuid, bool>) {
    let (mut send, mut rest) = (Vec::new(), HashMap::new());
    for (&id, &on) in old {
        if has_choice(id) {
            continue;
        }
        if has_issue(id) {
            send.push((id, on));
        } else {
            rest.insert(id, on);
        }
    }
    send.sort_unstable();
    (send, rest)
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

/// A new row for my choice. On the server, an insert of a row that already exists does nothing.
fn insert_op(me: Uuid, issue: Uuid, on: bool, at: i64) -> Op {
    let id = issue_subscription_id(me, issue);
    let row = IssueSubscription {
        id,
        user_id: me,
        issue_id: issue,
        subscribed: on,
        updated_at: at,
    };
    Op::Insert {
        model: ModelKind::IssueSubscription,
        id,
        fields: row.to_fields(),
    }
}

/// The writes that set `on` for `issue`. An existing row is changed. Otherwise the row is
/// inserted and then changed: before a full sync the pool may not hold a row the server has, and
/// the insert alone would leave that row as it was.
fn choice_ops(me: Uuid, issue: Uuid, on: bool, exists: bool, at: i64) -> Vec<Op> {
    let id = issue_subscription_id(me, issue);
    let fields = [
        ("subscribed".to_string(), Value::Bool(on)),
        ("updated_at".to_string(), Value::Int(at)),
    ]
    .into();
    let update = Op::Update {
        model: ModelKind::IssueSubscription,
        id,
        fields,
    };
    if exists {
        vec![update]
    } else {
        vec![insert_op(me, issue, on, at), update]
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
            .flat_map(|id| {
                choice_ops(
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

    /// Once per workspace connection, after its first full sync: send the choices an older build
    /// kept in this computer's file for this workspace's issues, and leave the rest in the file for
    /// the other workspaces. The writes wait in the sync outbox, which outlives a quit. Inserts
    /// only: a choice the server already holds is newer and stays.
    pub(crate) fn move_local_subscriptions(&mut self, cx: &mut Context<Self>) {
        if self.subs_moved || !self.conn_is_synced() {
            return;
        }
        self.subs_moved = true;
        let Some(path) = legacy_path() else {
            return;
        };
        let Some(old) = read_legacy(&path) else {
            return;
        };
        if let Err(e) = keep_original(&path) {
            // Without the copy, leave the file untouched and try again next time.
            tracing::warn!("could not copy the old subscriptions file: {e}");
            return;
        }
        let me = self.me;
        let (send, rest) = self.sync.read(|c| {
            plan_move(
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
                .map(|(id, on)| insert_op(me, *id, *on, at))
                .collect();
            self.mutate(ops, cx);
        }
        if let Err(e) = write_back(&path, &rest) {
            tracing::warn!("could not update the old subscriptions file: {e}");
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
    fn server_choices_win_this_workspace_is_sent_and_the_rest_is_kept() {
        let (kept, theirs, other_ws) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let muted = Uuid::from_u128(4);
        let old: HashMap<Uuid, bool> = [
            (kept, true),
            (theirs, true),
            (other_ws, true),
            (muted, false),
        ]
        .into_iter()
        .collect();
        let (send, rest) = plan_move(&old, |id| id == theirs, |id| id != other_ws);
        assert_eq!(send, vec![(kept, true), (muted, false)]);
        assert_eq!(rest, [(other_ws, true)].into_iter().collect());
    }

    #[test]
    fn a_change_of_mind_updates_and_a_first_choice_inserts_then_updates() {
        let (me, issue) = (Uuid::from_u128(7), Uuid::from_u128(8));
        let id = issue_subscription_id(me, issue);
        let ops = choice_ops(me, issue, false, true, 5);
        let [
            Op::Update {
                id: got, fields, ..
            },
        ] = ops.as_slice()
        else {
            panic!("{ops:?}");
        };
        assert_eq!(*got, id);
        assert_eq!(fields.get("subscribed"), Some(&Value::Bool(false)));
        let ops = choice_ops(me, issue, true, false, 5);
        let [
            Op::Insert { id: a, fields, .. },
            Op::Update {
                id: b, fields: set, ..
            },
        ] = ops.as_slice()
        else {
            panic!("{ops:?}");
        };
        assert_eq!((*a, *b), (id, id));
        assert_eq!(fields.get("user_id"), Some(&Value::Id(me)));
        assert_eq!(set.get("subscribed"), Some(&Value::Bool(true)));
    }

    #[test]
    fn the_file_keeps_other_workspaces_choices_and_a_copy_of_the_original() {
        let dir = std::env::temp_dir().join(format!("tracklet-subs-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("subscriptions.json");
        let backup = dir.join("subscriptions.migrated.json");
        let (here, there) = (Uuid::from_u128(9), Uuid::from_u128(10));
        let original = format!("{{\"{here}\":false,\"{there}\":true}}");
        std::fs::write(&path, &original).unwrap();
        let old = read_legacy(&path).unwrap();
        assert_eq!(old.len(), 2);

        // First workspace: sends `here`, keeps `there` in the file, copies the original.
        keep_original(&path).unwrap();
        let (_, rest) = plan_move(&old, |_| false, |id| id == here);
        write_back(&path, &rest).unwrap();
        assert_eq!(
            read_legacy(&path),
            Some([(there, true)].into_iter().collect())
        );
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);

        // Second workspace: sends `there`; the file goes, the first copy stays as it was.
        keep_original(&path).unwrap();
        let (_, rest) = plan_move(&read_legacy(&path).unwrap(), |_| false, |_| true);
        write_back(&path, &rest).unwrap();
        assert!(!path.exists());
        assert_eq!(read_legacy(&path), None);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
