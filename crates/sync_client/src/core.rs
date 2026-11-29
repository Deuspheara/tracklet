//! The client sync state machine. No IO, no clocks, no threads: the caller feeds it server
//! messages and local mutations and drains outgoing messages and persistence batches.
//! That makes it deterministic, simulatable, and reusable from a future mobile client.
use crate::apply::*;
use crate::latency::LatencyStats;
use crate::pool::Pool;
use model::*;
use protocol::*;
use std::collections::{BTreeMap, HashMap, VecDeque};
use uuid::Uuid;

pub const IN_FLIGHT_WINDOW: usize = 64;
type Key = (ModelKind, Uuid);

mod undo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conn {
    Disconnected,
    Handshaking,
    CatchingUp,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxState {
    Pending,
    InFlight,
    /// Acknowledged with this sync_id; kept until a delta >= sync_id is applied.
    Acked(i64),
}

#[derive(Clone, Debug)]
pub struct PendingTx {
    pub tx: Transaction,
    pub state: TxState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A quiet toast (rejected transaction etc.).
    Toast(String),
    /// Local data is too old or access changed: fetch a bootstrap and call `install_bootstrap`.
    NeedBootstrap,
    /// The server refused the connection for good (version/auth).
    Fatal(RejectReason),
}

/// What must be written to the local database (one SQLite transaction per batch).
#[derive(Default, Debug, Clone)]
pub struct PersistBatch {
    pub replace_all: bool,
    pub cursor: Option<i64>,
    pub groups: Option<Vec<Uuid>>,
    pub rows: BTreeMap<Key, Option<Row>>,
    pub outbox_put: Vec<Transaction>,
    pub outbox_del: Vec<Uuid>,
}
impl PersistBatch {
    /// Fold a later batch into this one (the persistence thread writes merged batches).
    pub fn merge(&mut self, later: PersistBatch) {
        if later.replace_all {
            *self = later;
            return;
        }
        self.cursor = later.cursor.or(self.cursor);
        self.groups = later.groups.or(self.groups.take());
        self.rows.extend(later.rows);
        for tx in later.outbox_put {
            self.outbox_del.retain(|d| *d != tx.tx_id);
            self.outbox_put.retain(|t| t.tx_id != tx.tx_id);
            self.outbox_put.push(tx);
        }
        for id in later.outbox_del {
            self.outbox_put.retain(|t| t.tx_id != id);
            self.outbox_del.push(id);
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.replace_all
            && self.cursor.is_none()
            && self.groups.is_none()
            && self.rows.is_empty()
            && self.outbox_put.is_empty()
            && self.outbox_del.is_empty()
    }
}

pub struct ClientCore {
    pub workspace_id: Uuid,
    pub user_id: Uuid,
    pub client_id: Uuid,
    pub pool: Pool,
    shadow: HashMap<Key, Option<Row>>,
    ref_counts: HashMap<Key, u32>,
    pending: VecDeque<PendingTx>,
    pub cursor: i64,
    pub groups: Vec<Uuid>,
    floors: HashMap<Uuid, i64>,
    pub conn: Conn,
    held: BTreeMap<(i64, i64), Packet>,
    range_req: Option<(i64, i64, i64)>,
    control: Vec<ClientMsg>,
    history: undo::History,
    pub events: Vec<Event>,
    persist: PersistBatch,
    pub latency: LatencyStats,
    id_gen: Box<dyn FnMut() -> Uuid + Send>,
    held_snapshots: Vec<(Uuid, i64, i64, Vec<Row>)>,
    /// Groups gained through a Covering action whose snapshot has not been installed yet.
    /// Never persisted as groups: a restart must notice the group is incomplete.
    /// (group, sync_id of the Covering action that granted it); the matching snapshot completes it.
    unsynced: Vec<(Uuid, i64)>,
    need_bootstrap: bool,
    last_ping: i64,
    ping_interval_ms: i64,
}

impl ClientCore {
    pub fn new(workspace_id: Uuid, user_id: Uuid, client_id: Uuid) -> Self {
        ClientCore {
            workspace_id,
            user_id,
            client_id,
            pool: Pool::new(),
            shadow: HashMap::new(),
            ref_counts: HashMap::new(),
            pending: VecDeque::new(),
            cursor: 0,
            groups: vec![],
            floors: HashMap::new(),
            conn: Conn::Disconnected,
            held: BTreeMap::new(),
            range_req: None,
            control: vec![],
            history: Default::default(),
            events: vec![],
            persist: PersistBatch::default(),
            latency: LatencyStats::default(),
            id_gen: Box::new(Uuid::now_v7),
            held_snapshots: vec![],
            unsynced: vec![],
            need_bootstrap: false,
            last_ping: 0,
            ping_interval_ms: 15_000,
        }
    }

    /// Replace the id source (the simulation injects a seeded generator).
    pub fn set_id_gen(&mut self, f: impl FnMut() -> Uuid + Send + 'static) {
        self.id_gen = Box::new(f);
    }
    /// Queue a control message (presence) for the next `poll_outgoing`.
    pub fn queue_control(&mut self, m: ClientMsg) {
        self.control.push(m);
    }
    /// The runtime re-bootstraps when this flag is set (set by a NeedBootstrap event).
    pub fn queue_bootstrap_flag(&mut self) {
        self.need_bootstrap = true;
    }
    pub fn take_bootstrap_flag(&mut self) -> bool {
        std::mem::take(&mut self.need_bootstrap)
    }
    pub fn take_bootstrap_flag_peek(&self) -> bool {
        self.need_bootstrap
    }
    pub fn set_ping_interval(&mut self, ms: i64) {
        self.ping_interval_ms = ms;
    }
    pub fn new_id(&mut self) -> Uuid {
        (self.id_gen)()
    }

    // ---------- status ----------
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
    pub fn inflight_count(&self) -> usize {
        self.pending
            .iter()
            .filter(|p| p.state == TxState::InFlight)
            .count()
    }
    pub fn pending_txs(&self) -> impl Iterator<Item = &PendingTx> {
        self.pending.iter()
    }
    pub fn take_persist(&mut self) -> PersistBatch {
        std::mem::take(&mut self.persist)
    }
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    /// True when nothing is outstanding and the pool equals the confirmed server state.
    pub fn is_quiescent(&self) -> bool {
        self.pending.is_empty() && self.shadow.is_empty()
    }

    // ---------- pool plumbing ----------
    fn set_pool(&mut self, key: Key, row: Option<Row>) {
        match row {
            Some(r) => {
                self.pool.set(r);
            }
            None => {
                self.pool.remove(key.0, key.1);
            }
        }
    }

    fn ensure_shadow(&mut self, key: Key) {
        if !self.shadow.contains_key(&key) {
            self.shadow
                .insert(key, self.pool.get(key.0, key.1).cloned());
        }
    }

    fn recompute(&mut self, key: Key) {
        let Some(base) = self.shadow.get(&key).cloned() else {
            return;
        };
        let mut cur = base;
        for p in &self.pending {
            for op in p.tx.ops.iter().filter(|o| o.target() == key) {
                cur = apply_op(cur, op, self.workspace_id, p.tx.client_ts);
            }
        }
        self.set_pool(key, cur);
    }

    fn server_get(&self, key: Key) -> Option<Row> {
        match self.shadow.get(&key) {
            Some(b) => b.clone(),
            None => self.pool.get(key.0, key.1).cloned(),
        }
    }

    /// Write a server-confirmed row (or deletion): persisted as-is, overlaid with pending ops for display.
    fn server_set(&mut self, key: Key, row: Option<Row>) {
        self.persist.rows.insert(key, row.clone());
        if let Some(slot) = self.shadow.get_mut(&key) {
            *slot = row;
            self.recompute(key);
        } else {
            self.set_pool(key, row);
        }
    }

    fn enqueue(&mut self, ptx: PendingTx) {
        for op in &ptx.tx.ops {
            *self.ref_counts.entry(op.target()).or_default() += 1;
        }
        self.persist.outbox_put.push(ptx.tx.clone());
        self.pending.push_back(ptx);
    }

    fn release_keys(&mut self, tx: &Transaction) {
        for op in &tx.ops {
            let key = op.target();
            let n = self.ref_counts.get_mut(&key).map(|c| {
                *c -= 1;
                *c
            });
            if n == Some(0) {
                self.ref_counts.remove(&key);
                let base = self.shadow.remove(&key).flatten();
                self.set_pool(key, base);
            } else {
                self.recompute(key);
            }
        }
    }

    fn remove_pending(&mut self, idx: usize) -> PendingTx {
        let p = self.pending.remove(idx).expect("index in range");
        self.persist.outbox_del.push(p.tx.tx_id);
        self.release_keys(&p.tx);
        p
    }

    // ---------- local mutations ----------
    pub fn mutate(&mut self, ops: Vec<Op>, now_ms: i64) -> Result<Uuid, ValidationError> {
        let id = self.new_id();
        self.mutate_with_id(id, ops, now_ms)
    }

    pub fn mutate_with_id(
        &mut self,
        tx_id: Uuid,
        ops: Vec<Op>,
        now_ms: i64,
    ) -> Result<Uuid, ValidationError> {
        let inverse = self.apply_local(tx_id, ops, now_ms)?;
        self.record_action(tx_id, inverse);
        Ok(tx_id)
    }

    fn apply_local(
        &mut self,
        tx_id: Uuid,
        ops: Vec<Op>,
        now_ms: i64,
    ) -> Result<Vec<Op>, ValidationError> {
        if ops.len() > MAX_OPS_PER_TX {
            return Err(ValidationError::Rule("too many operations".into()));
        }
        for op in &ops {
            match op {
                Op::Insert { model, fields, .. } => validate_fields(*model, fields, true)?,
                Op::Update { model, fields, .. } => validate_fields(*model, fields, false)?,
                _ => {}
            }
        }
        let mut inverse = vec![];
        for op in &ops {
            let key = op.target();
            self.ensure_shadow(key);
            let before = self.pool.get(key.0, key.1).cloned();
            if let Some(inv) = inverse_of(before.as_ref(), op) {
                inverse.push(inv);
            }
            let after = apply_op(before, op, self.workspace_id, now_ms);
            self.set_pool(key, after);
        }
        inverse.reverse();
        self.enqueue(PendingTx {
            tx: Transaction {
                tx_id,
                ops,
                client_ts: now_ms,
            },
            state: TxState::Pending,
        });
        Ok(inverse)
    }

    /// Like `mutate` for a single-field edit that may merge into a still-pending edit of the
    /// same entity (typing, dragging). Returns the id of the transaction that carries it.
    pub fn mutate_coalesced(
        &mut self,
        model: ModelKind,
        id: Uuid,
        fields: Fields,
        now_ms: i64,
    ) -> Result<Uuid, ValidationError> {
        validate_fields(model, &fields, false)?;
        let key = (model, id);
        if let Some(last) = self.pending.back_mut()
            && last.state == TxState::Pending
            && let [
                Op::Update {
                    model: m,
                    id: i,
                    fields: f,
                },
            ] = last.tx.ops.as_mut_slice()
            && (*m, *i) == key
        {
            let before = self.pool.get(model, id).cloned();
            let tx_id = last.tx.tx_id;
            f.extend(fields.clone());
            last.tx.client_ts = now_ms;
            let snapshot = last.tx.clone();
            if let Some(b) = before {
                self.history.coalesce(tx_id, &b, &fields);
            }
            self.persist.outbox_put.push(snapshot);
            self.recompute(key);
            return Ok(tx_id);
        }
        self.mutate(vec![Op::Update { model, id, fields }], now_ms)
    }

    // ---------- connection ----------
    pub fn begin_handshake(&mut self, token: String) -> ClientMsg {
        self.conn = Conn::Handshaking;
        self.held_snapshots.clear();
        self.held.clear();
        self.range_req = None;
        for p in &mut self.pending {
            if p.state == TxState::InFlight {
                p.state = TxState::Pending;
            }
        }
        ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: self.cursor,
            client_id: self.client_id,
            token,
        }
    }

    pub fn on_disconnect(&mut self) {
        self.conn = Conn::Disconnected;
        self.held_snapshots.clear();
        self.held.clear();
        self.range_req = None;
        self.control.clear();
        for p in &mut self.pending {
            if p.state == TxState::InFlight {
                p.state = TxState::Pending;
            }
        }
    }

    /// Messages to send now: control messages, then pending transactions up to the window.
    pub fn poll_outgoing(&mut self) -> Vec<ClientMsg> {
        let mut out = std::mem::take(&mut self.control);
        if matches!(self.conn, Conn::CatchingUp | Conn::Live) {
            let mut inflight = self.inflight_count();
            for p in self.pending.iter_mut() {
                if inflight >= IN_FLIGHT_WINDOW {
                    break;
                }
                if p.state == TxState::Pending {
                    p.state = TxState::InFlight;
                    inflight += 1;
                    out.push(ClientMsg::Tx(p.tx.clone()));
                }
            }
        }
        out
    }

    pub fn tick(&mut self, now_ms: i64) {
        if self.conn == Conn::Live && now_ms - self.last_ping >= self.ping_interval_ms {
            self.last_ping = now_ms;
            self.control.push(ClientMsg::Ping(now_ms as u64));
        }
        if let Some((from, to, at)) = self.range_req
            && now_ms - at > 1500
        {
            self.control.push(ClientMsg::Range {
                from_exclusive: from,
                to_inclusive: to,
            });
            self.range_req = Some((from, to, now_ms));
        }
    }

    // ---------- server messages ----------
    pub fn on_server(&mut self, msg: ServerMsg, now_ms: i64) {
        match msg {
            ServerMsg::Welcome { sync_groups, .. } => {
                // Reconcile groups: anything the server grants that we never completed needs a
                // bootstrap; anything we hold that it no longer grants is purged.
                let synced: Vec<Uuid> = self
                    .groups
                    .iter()
                    .copied()
                    .filter(|g| !self.unsynced.iter().any(|(u, _)| u == g))
                    .collect();
                let missing = sync_groups.iter().any(|g| !synced.contains(g));
                if self.cursor > 0 && missing {
                    self.conn = Conn::Disconnected;
                    self.events.push(Event::NeedBootstrap);
                    return;
                }
                self.conn = Conn::CatchingUp;
                let lost = synced.iter().any(|g| !sync_groups.contains(g));
                self.unsynced.clear();
                if self.groups != sync_groups {
                    self.groups = sync_groups.clone();
                    self.persist.groups = Some(sync_groups);
                }
                if lost {
                    self.purge_invisible();
                }
            }
            ServerMsg::Reject { reason, .. } => {
                self.conn = Conn::Disconnected;
                self.events.push(match reason {
                    RejectReason::NeedBootstrap => Event::NeedBootstrap,
                    r => Event::Fatal(r),
                });
            }
            ServerMsg::Live { .. } => self.conn = Conn::Live,
            ServerMsg::Ack { tx_id, sync_id } => {
                if let Some(p) = self.pending.iter_mut().find(|p| p.tx.tx_id == tx_id) {
                    p.state = TxState::Acked(sync_id);
                }
                self.try_confirm();
            }
            ServerMsg::Nack { tx_id, error } => {
                if let Some(i) = self.pending.iter().position(|p| p.tx.tx_id == tx_id) {
                    // Rollback + re-apply later pending ops (via release_keys).
                    let rejected = self.remove_pending(i);
                    self.history.forget(&rejected.tx);
                    self.events
                        .push(Event::Toast(format!("Change rejected: {error}")));
                }
            }
            ServerMsg::Delta(p) => self.on_delta(p, now_ms),
            ServerMsg::GroupSnapshot {
                group,
                at_sync_id,
                covering_sync_id,
                rows,
            } => {
                self.held_snapshots
                    .push((group, at_sync_id, covering_sync_id, rows));
                self.drain_snapshots();
            }
            ServerMsg::Tip { sync_id } => {
                if sync_id > self.cursor
                    && self.held.is_empty()
                    && self.range_req.is_none_or(|(f, t, at)| {
                        (f, t) != (self.cursor, sync_id) || now_ms - at > 1500
                    })
                {
                    self.control.push(ClientMsg::Range {
                        from_exclusive: self.cursor,
                        to_inclusive: sync_id,
                    });
                    self.range_req = Some((self.cursor, sync_id, now_ms));
                }
            }
            ServerMsg::Pong(_) | ServerMsg::Presence(_) => {}
        }
    }

    /// Install group snapshots whose group we have been told we gained. Snapshots that arrive
    /// before their Covering action wait for it; stale ones force a re-bootstrap.
    fn drain_snapshots(&mut self) {
        let held = std::mem::take(&mut self.held_snapshots);
        for (group, at, covering, rows) in held {
            if self.cursor < covering {
                self.held_snapshots.push((group, at, covering, rows)); // its Covering action is not applied yet
                continue;
            }
            // Only the snapshot of the *latest* gain completes the group; older ones are stale.
            if !self.groups.contains(&group) || !self.unsynced.contains(&(group, covering)) {
                continue; // lost again since, regained later, or already installed (duplicate)
            }
            if at < self.cursor {
                // Newer deltas were already applied; applying this could regress or resurrect rows.
                self.events.push(Event::NeedBootstrap);
                continue;
            }
            self.floors.insert(group, at);
            // The snapshot replaces the group's content: rows created by deltas that were applied
            // between the Covering action and the snapshot, but deleted before it, must go.
            let keep: std::collections::HashSet<Key> =
                rows.iter().map(|r| (r.model, r.id)).collect();
            let mut stale: Vec<Key> = vec![];
            for m in ModelKind::ALL {
                for r in self.pool.all(*m) {
                    let groups = match self.shadow.get(&(r.model, r.id)) {
                        Some(Some(b)) => &b.groups,
                        _ => &r.groups,
                    };
                    if groups.contains(&group) && !keep.contains(&(r.model, r.id)) {
                        stale.push((r.model, r.id));
                    }
                }
            }
            for (key, base) in &self.shadow {
                if let Some(b) = base
                    && b.groups.contains(&group)
                    && !keep.contains(key)
                    && !stale.contains(key)
                {
                    stale.push(*key);
                }
            }
            stale.sort();
            for key in stale {
                self.server_set(key, None);
            }
            for r in rows {
                let key = (r.model, r.id);
                self.server_set(key, Some(r));
            }
            self.unsynced.retain(|(g, _)| *g != group);
            self.persist.groups = Some(self.synced_groups());
        }
    }

    fn synced_groups(&self) -> Vec<Uuid> {
        self.groups
            .iter()
            .copied()
            .filter(|g| !self.unsynced.iter().any(|(u, _)| u == g))
            .collect()
    }

    fn on_delta(&mut self, pkt: Packet, now_ms: i64) {
        if pkt.to_sync_id <= self.cursor {
            self.try_confirm();
            return;
        }
        if pkt.from_sync_id > self.cursor {
            self.held.insert((pkt.from_sync_id, pkt.to_sync_id), pkt);
            self.request_range(now_ms);
            return;
        }
        self.apply_packet(pkt, now_ms);
        while let Some(k) = self
            .held
            .keys()
            .find(|(from, _)| *from <= self.cursor)
            .copied()
        {
            let p = self.held.remove(&k).expect("present");
            if p.to_sync_id > self.cursor {
                self.apply_packet(p, now_ms);
            }
        }
        self.held.retain(|_, p| p.to_sync_id > self.cursor);
        if self.held.is_empty() {
            self.range_req = None;
        } else {
            self.range_req = None;
            self.request_range(now_ms);
        }
        self.drain_snapshots();
        self.try_confirm();
    }

    fn request_range(&mut self, now_ms: i64) {
        let Some(first) = self.held.keys().map(|(from, _)| *from).min() else {
            return;
        };
        let want = (self.cursor, first);
        if self.range_req.is_some_and(|(f, t, _)| (f, t) == want) {
            return;
        }
        self.control.push(ClientMsg::Range {
            from_exclusive: want.0,
            to_inclusive: want.1,
        });
        self.range_req = Some((want.0, want.1, now_ms));
    }

    fn visible(&self, a: &SyncAction) -> bool {
        a.groups.iter().any(|g| {
            self.groups.contains(g) && a.sync_id > self.floors.get(g).copied().unwrap_or(0)
        })
    }

    fn apply_packet(&mut self, pkt: Packet, now_ms: i64) {
        for a in pkt.actions {
            if a.sync_id <= self.cursor {
                continue;
            }
            self.latency.record(now_ms - a.ts);
            if self.visible(&a) {
                self.apply_action(&a);
            }
        }
        self.cursor = pkt.to_sync_id;
        self.persist.cursor = Some(self.cursor);
    }

    fn apply_action(&mut self, a: &SyncAction) {
        let key = (a.model, a.model_id);
        match a.action {
            Action::Insert => {
                let mut row = Row::new(a.model, a.model_id, a.data.clone());
                row.groups = if a.row_groups.is_empty() {
                    a.groups.clone()
                } else {
                    a.row_groups.clone()
                };
                self.server_set(key, Some(row));
            }
            Action::Update | Action::Archive | Action::Unarchive => {
                if let Some(mut row) = self.server_get(key) {
                    merge_server_fields(&mut row, &a.data);
                    row.groups = if a.row_groups.is_empty() {
                        a.groups.clone()
                    } else {
                        a.row_groups.clone()
                    };
                    if row.groups.iter().any(|g| self.groups.contains(g)) {
                        self.server_set(key, Some(row));
                    } else {
                        self.server_set(key, None); // moved out of our visibility
                    }
                }
            }
            Action::Delete => self.server_set(key, None),
            Action::Covering => {
                if a.data.get("user_id").and_then(Value::as_id) != Some(self.user_id) {
                    return;
                }
                let gained = a
                    .data
                    .get("gained")
                    .and_then(Value::as_ids)
                    .unwrap_or(&[])
                    .to_vec();
                let lost = a
                    .data
                    .get("lost")
                    .and_then(Value::as_ids)
                    .unwrap_or(&[])
                    .to_vec();
                for g in gained {
                    if !self.groups.contains(&g) {
                        self.groups.push(g);
                    }
                    // a regain supersedes any earlier, incomplete gain of the same group
                    self.unsynced.retain(|(u, _)| *u != g);
                    self.unsynced.push((g, a.sync_id));
                }
                if !lost.is_empty() {
                    self.groups.retain(|g| !lost.contains(g));
                    self.purge_invisible();
                }
                self.unsynced.retain(|(g, _)| self.groups.contains(g));
                self.persist.groups = Some(self.synced_groups());
            }
        }
    }

    /// Drop everything no longer visible in any of our groups (memory and local database).
    fn purge_invisible(&mut self) {
        let mut gone: Vec<Key> = vec![];
        let hidden = |groups: &[Uuid], mine: &[Uuid]| !groups.iter().any(|g| mine.contains(g));
        for m in ModelKind::ALL {
            for r in self.pool.all(*m) {
                // Rows with pending edits are judged by their confirmed (shadow) version.
                let groups = match self.shadow.get(&(r.model, r.id)) {
                    Some(Some(b)) => &b.groups,
                    _ => &r.groups,
                };
                if hidden(groups, &self.groups) {
                    gone.push((r.model, r.id));
                }
            }
        }
        // Rows hidden from the pool by a pending local edit (e.g. delete) still have a stale shadow copy.
        for (key, base) in &self.shadow {
            if let Some(b) = base
                && hidden(&b.groups, &self.groups)
                && !gone.contains(key)
            {
                gone.push(*key);
            }
        }
        gone.sort();
        for key in gone {
            self.server_set(key, None);
            // pending edits of an entity we can no longer see are dropped silently
        }
    }

    fn try_confirm(&mut self) {
        let mut i = 0;
        while i < self.pending.len() {
            if matches!(self.pending[i].state, TxState::Acked(s) if s <= self.cursor) {
                self.remove_pending(i);
            } else {
                i += 1;
            }
        }
    }

    // ---------- bootstrap & local start ----------
    /// Replace all confirmed state with a bootstrap taken at `sync_id`; pending local edits are kept
    /// and re-applied on top.
    pub fn install_bootstrap(&mut self, sync_id: i64, groups: Vec<Uuid>, rows: Vec<Row>) {
        self.pool.clear();
        self.shadow.clear();
        self.held_snapshots.clear();
        self.held.clear();
        self.range_req = None;
        self.floors.clear();
        self.groups = groups.clone();
        self.unsynced.clear();
        self.cursor = sync_id;
        self.persist = PersistBatch {
            replace_all: true,
            cursor: Some(sync_id),
            groups: Some(groups),
            ..Default::default()
        };
        for r in rows {
            self.persist.rows.insert((r.model, r.id), Some(r.clone()));
            self.pool.set(r);
        }
        let keys: Vec<Key> = self.ref_counts.keys().copied().collect();
        for key in keys {
            self.shadow
                .insert(key, self.pool.get(key.0, key.1).cloned());
            self.recompute(key);
        }
        for p in &mut self.pending {
            if p.state == TxState::InFlight {
                p.state = TxState::Pending;
            }
        }
        for p in self.pending.iter() {
            self.persist.outbox_put.push(p.tx.clone());
        }
        self.try_confirm();
    }

    /// Bootstrap from per-group snapshots taken at different sync_ids. The cursor starts at the
    /// oldest one; each group's floor makes deltas already contained in its snapshot be skipped.
    pub fn install_snapshots(&mut self, groups: Vec<Uuid>, parts: Vec<(Uuid, i64, Vec<Row>)>) {
        let min = parts.iter().map(|p| p.1).min().unwrap_or(0);
        let floors: Vec<(Uuid, i64)> = parts.iter().map(|p| (p.0, p.1)).collect();
        let rows: Vec<Row> = parts.into_iter().flat_map(|p| p.2).collect();
        self.install_bootstrap(min, groups, rows);
        for (g, at) in floors {
            self.floors.insert(g, at);
        }
    }

    /// Start from the local database: confirmed rows, cursor, groups and the replayed outbox.
    pub fn hydrate(
        &mut self,
        rows: Vec<Row>,
        cursor: i64,
        groups: Vec<Uuid>,
        outbox: Vec<Transaction>,
    ) {
        for r in rows {
            self.pool.set(r);
        }
        self.cursor = cursor;
        self.groups = groups;
        for tx in outbox {
            for op in &tx.ops {
                self.ensure_shadow(op.target());
            }
            let ts = tx.client_ts;
            for op in &tx.ops {
                let key = op.target();
                let before = self.pool.get(key.0, key.1).cloned();
                let after = apply_op(before, op, self.workspace_id, ts);
                self.set_pool(key, after);
            }
            self.pending.push_back(PendingTx {
                tx,
                state: TxState::Pending,
            });
            let last = self.pending.back().expect("just pushed").tx.clone();
            for op in &last.ops {
                *self.ref_counts.entry(op.target()).or_default() += 1;
            }
        }
    }

    /// Install rows from a lazy batch response. Rows already in the pool are authoritative
    /// (they receive every delta), so only absent rows are inserted.
    pub fn install_lazy(&mut self, rows: Vec<Row>) {
        for r in rows {
            let key = (r.model, r.id);
            if self.server_get(key).is_none() && r.groups.iter().any(|g| self.groups.contains(g)) {
                self.server_set(key, Some(r));
            }
        }
    }

    /// Debug description of everything the core knows about one entity.
    pub fn debug_key(&self, model: ModelKind, id: Uuid) -> String {
        let key = (model, id);
        let pend: Vec<String> = self
            .pending
            .iter()
            .filter(|p| p.tx.ops.iter().any(|o| o.target() == key))
            .map(|p| {
                format!(
                    "{:?}:{:?}",
                    p.state,
                    p.tx.ops
                        .iter()
                        .map(|o| match o {
                            Op::Insert { .. } => "ins",
                            Op::Update { .. } => "upd",
                            Op::LoroUpdate { .. } => "loro",
                            Op::Delete { .. } => "del",
                            Op::Archive { .. } => "arc",
                            Op::Unarchive { .. } => "unarc",
                        })
                        .collect::<Vec<_>>()
                )
            })
            .collect();
        format!(
            "pool={} shadow={:?} refs={:?} pending={pend:?} groups={:?}",
            self.pool.get(model, id).is_some(),
            self.shadow.get(&key).map(|s| s.is_some()),
            self.ref_counts.get(&key),
            self.groups
        )
    }

    /// Confirmed (non-optimistic) view of the state, for invariants in tests.
    pub fn confirmed_dump(&self) -> Vec<Row> {
        let mut v: Vec<Row> = vec![];
        for m in ModelKind::ALL {
            for r in self.pool.all(*m) {
                match self.shadow.get(&(r.model, r.id)) {
                    Some(Some(b)) => v.push(b.clone()),
                    Some(None) => {}
                    None => v.push(r.clone()),
                }
            }
        }
        for (k, b) in &self.shadow {
            if self.pool.get(k.0, k.1).is_none()
                && let Some(b) = b
            {
                v.push(b.clone());
            }
        }
        v.sort_by_key(|r| (r.model, r.id));
        v
    }
}
