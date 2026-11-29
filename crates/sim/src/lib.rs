//! Deterministic simulation: N clients against the real `sync_server` logic and the real
//! `sync_client` core, over a seeded hostile network. Same seed ⇒ same run, bit for bit.
//!
//! Faults: message delay, reordering and duplication (server→client), connection resets
//! (the in-flight messages vanish, as with a dropped TCP/WebSocket), partitions, bus message
//! loss (NATS), client crash/restart with outbox replay, membership changes (Covering).
//!
//! Invariants after healing the network: every client's pool equals the server state visible
//! to its groups, the outbox is empty, and every cursor reached the server's last sync_id.
use async_trait::async_trait;
use bus::{Bus, BusError, BusStream};
use futures::executor::block_on;
use model::*;
use parking_lot::Mutex;
use protocol::*;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::sync::Arc;
use sync_client::*;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

mod comments;
mod initiatives;

type Key = (ModelKind, Uuid);

#[derive(Clone, Default)]
struct CaptureBus(Arc<Mutex<Vec<Vec<u8>>>>);
#[async_trait]
impl Bus for CaptureBus {
    async fn publish(&self, _s: &str, payload: Vec<u8>) -> Result<(), BusError> {
        self.0.lock().push(payload);
        Ok(())
    }
    async fn subscribe(&self, _s: &str) -> Result<BusStream, BusError> {
        Ok(Box::pin(futures::stream::empty()))
    }
}

#[derive(Default, Clone)]
struct Disk {
    rows: BTreeMap<Key, Row>,
    cursor: i64,
    groups: Vec<Uuid>,
    /// In the order first written, like the SQLite store replays it.
    outbox: Vec<Transaction>,
}

impl Disk {
    /// Upsert an outbox transaction; a rewrite keeps its place in the queue.
    fn queue(&mut self, tx: &Transaction) {
        match self.outbox.iter_mut().find(|t| t.tx_id == tx.tx_id) {
            Some(t) => *t = tx.clone(),
            None => self.outbox.push(tx.clone()),
        }
    }

    /// Atomic write of everything except outbox puts (those are durable immediately).
    fn apply(&mut self, b: &PersistBatch) {
        if b.replace_all {
            self.rows.clear();
        }
        for (k, r) in &b.rows {
            match r {
                Some(r) => {
                    self.rows.insert(*k, r.clone());
                }
                None => {
                    self.rows.remove(k);
                }
            }
        }
        if let Some(c) = b.cursor {
            self.cursor = c;
        }
        if let Some(g) = &b.groups {
            self.groups = g.clone();
        }
        self.outbox.retain(|t| !b.outbox_del.contains(&t.tx_id));
    }
}

enum Ev {
    ToServer {
        ci: usize,
        epoch: u64,
        msg: ClientMsg,
    },
    ToClient {
        ci: usize,
        epoch: u64,
        msg: ServerMsg,
    },
    Bus {
        ci: usize,
        epoch: u64,
        pkt: Packet,
    },
    Reset {
        ci: usize,
        epoch: u64,
    },
}

struct SimClient {
    user: Uuid,
    role: i64,
    core: ClientCore,
    disk: Disk,
    unflushed: Vec<PersistBatch>,
    epoch: u64,
    online: bool,
    connected_at: i64,
    reconnect_at: i64,
    partitioned_until: i64,
    /// When the heartbeat notices the partition and the socket dies.
    detect_at: i64,
    last_c2s: i64,
    /// Handshake messages (Welcome, catch-up, Live) are ordered; later traffic may reorder after them.
    s2c_floor: i64,
    team_ids: Vec<Uuid>,
}

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub seed: u64,
    pub clients: usize,
    pub ticks: u64,
    pub txs: u64,
    pub nacks: u64,
    pub resets: u64,
    pub partitions: u64,
    pub crashes: u64,
    pub bootstraps: u64,
    pub covering: u64,
    pub bus_drops: u64,
    pub gap_requests: u64,
    pub rows: usize,
}

struct Params {
    delay_max: i64,
    p_dup: f64,
    p_reorder: f64,
    p_reset: f64,
    p_bus_drop: f64,
    p_partition: f64,
    p_crash: f64,
    p_member: f64,
}

struct Sim {
    rng: ChaCha8Rng,
    engine: Arc<Engine>,
    store: MemStore,
    capture: CaptureBus,
    clients: Vec<SimClient>,
    heap: BinaryHeap<Reverse<(i64, u64)>>,
    events: HashMap<u64, Ev>,
    seq: u64,
    now: i64,
    sessions: BTreeMap<usize, (u64, Session)>,
    world: World,
    team_b: Uuid,
    states_b: Vec<Uuid>,
    p: Params,
    chaos: bool,
    comments: comments::CommentLog,
    rep: Report,
}

impl Sim {
    fn uuid(&mut self) -> Uuid {
        Uuid::from_u128(self.rng.random::<u128>() | (7u128 << 76))
    }
    fn chance(&mut self, p: f64) -> bool {
        self.chaos && self.rng.random_bool(p)
    }
    fn delay(&mut self) -> i64 {
        self.rng.random_range(1..=self.p.delay_max)
    }
    fn push(&mut self, at: i64, ev: Ev) {
        self.seq += 1;
        self.heap.push(Reverse((at, self.seq)));
        self.events.insert(self.seq, ev);
    }

    fn ctx(&self, ci: usize) -> AuthCtx {
        user_ctx(self.world.ws, self.clients[ci].user)
    }

    fn reachable(&self, ci: usize) -> bool {
        self.clients[ci].online && self.now >= self.clients[ci].partitioned_until
    }

    fn send_c2s(&mut self, ci: usize, msg: ClientMsg) {
        if !self.reachable(ci) {
            return;
        }
        let epoch = self.clients[ci].epoch;
        let at = (self.now + self.delay()).max(self.clients[ci].last_c2s);
        self.clients[ci].last_c2s = at;
        if self.chance(self.p.p_reset) {
            self.push(at, Ev::Reset { ci, epoch });
            return;
        }
        self.push(at, Ev::ToServer { ci, epoch, msg });
    }

    fn send_s2c(&mut self, ci: usize, epoch: u64, msg: ServerMsg, ordered: bool) {
        if self.clients[ci].epoch != epoch || !self.reachable(ci) {
            return;
        }
        let mut at = self.now + self.delay();
        if ordered {
            at = at.max(self.clients[ci].s2c_floor + 1);
            self.clients[ci].s2c_floor = at;
        } else {
            at = at.max(self.clients[ci].s2c_floor + 1);
            if self.chance(self.p.p_reorder) {
                at += self.rng.random_range(0..self.p.delay_max * 3);
            }
        }
        if self.chance(self.p.p_reset) {
            self.push(at, Ev::Reset { ci, epoch });
            return;
        }
        if !ordered && self.chance(self.p.p_dup) {
            let at2 = at + self.rng.random_range(0..self.p.delay_max * 2);
            self.push(
                at2,
                Ev::ToClient {
                    ci,
                    epoch,
                    msg: msg.clone(),
                },
            );
        }
        self.push(at, Ev::ToClient { ci, epoch, msg });
    }

    fn disconnect(&mut self, ci: usize) {
        if std::env::var("SIM_TRACE").is_ok() {
            eprintln!("t={} c{ci} DISCONNECT", self.now);
        }
        let backoff = self.rng.random_range(20..400);
        let c = &mut self.clients[ci];
        c.online = false;
        c.epoch += 1;
        c.core.on_disconnect();
        c.reconnect_at = self.now + backoff;
        self.sessions.remove(&ci);
    }

    fn connect(&mut self, ci: usize) {
        let c = &mut self.clients[ci];
        c.epoch += 1;
        c.online = true;
        c.connected_at = self.now;
        c.last_c2s = self.now;
        c.s2c_floor = self.now;
        let hello = c.core.begin_handshake(String::new());
        self.sessions.remove(&ci);
        self.send_c2s(ci, hello);
    }

    fn pump_client(&mut self, ci: usize) {
        // outbox puts are durable at once; the rest is flushed later and may be lost in a crash
        let batch = self.clients[ci].core.take_persist();
        if !batch.is_empty() {
            let c = &mut self.clients[ci];
            for tx in &batch.outbox_put {
                if !batch.outbox_del.contains(&tx.tx_id) {
                    c.disk.queue(tx);
                }
            }
            if batch.replace_all {
                c.disk.apply(&batch);
                c.unflushed.clear();
            } else {
                c.unflushed.push(batch);
            }
        }
        for e in self.clients[ci].core.take_events() {
            if std::env::var("SIM_TRACE").is_ok() {
                eprintln!("t={} c{ci} EVENT {e:?}", self.now);
            }
            match e {
                Event::NeedBootstrap => self.bootstrap(ci),
                Event::Toast(_) => self.rep.nacks += 1,
                Event::Fatal(r) => panic!("fatal reject for client {ci}: {r:?}"),
            }
        }
        let out = self.clients[ci].core.poll_outgoing();
        for m in out {
            if matches!(m, ClientMsg::Tx(_)) {
                self.rep.txs += 1;
            }
            if matches!(m, ClientMsg::Range { .. }) {
                self.rep.gap_requests += 1;
            }
            self.send_c2s(ci, m);
        }
    }

    fn bootstrap(&mut self, ci: usize) {
        self.rep.bootstraps += 1;
        let ctx = self.ctx(ci);
        let (sid, groups, rows) = block_on(self.engine.bootstrap(&ctx)).expect("bootstrap");
        self.disconnect(ci);
        self.clients[ci].core.install_bootstrap(sid, groups, rows);
        let c = &mut self.clients[ci];
        let b = c.core.take_persist();
        c.disk.apply(&b);
        c.unflushed.clear();
        for tx in &b.outbox_put {
            c.disk.queue(tx);
        }
        c.reconnect_at = self.now + 1;
    }

    fn route_bus(&mut self) {
        let captured: Vec<Vec<u8>> = std::mem::take(&mut *self.capture.0.lock());
        for bytes in captured {
            let pkt: Packet = self.engine.codec.decode(&bytes).expect("packet");
            let live: Vec<(usize, u64)> =
                self.sessions.iter().map(|(ci, (e, _))| (*ci, *e)).collect();
            for (ci, epoch) in live {
                if self.chaos && self.rng.random_bool(self.p.p_bus_drop) {
                    self.rep.bus_drops += 1;
                    continue;
                }
                let at = self.now + self.delay();
                self.push(
                    at,
                    Ev::Bus {
                        ci,
                        epoch,
                        pkt: pkt.clone(),
                    },
                );
            }
        }
    }

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Reset { ci, epoch } => {
                if self.clients[ci].epoch == epoch && self.clients[ci].online {
                    self.rep.resets += 1;
                    self.disconnect(ci);
                }
            }
            Ev::ToServer { ci, epoch, msg } => {
                if self.clients[ci].epoch != epoch || !self.clients[ci].online {
                    return;
                }
                let is_hello = matches!(msg, ClientMsg::Hello { .. });
                let out = if is_hello {
                    match block_on(Session::hello(self.engine.clone(), self.ctx(ci), &msg)) {
                        Ok((s, msgs)) => {
                            self.sessions.insert(ci, (epoch, s));
                            msgs
                        }
                        Err(msgs) => msgs,
                    }
                } else if let Some((e, s)) = self.sessions.get_mut(&ci) {
                    if *e != epoch {
                        return;
                    }
                    block_on(s.on_client(msg))
                } else {
                    return;
                };
                self.route_bus();
                for m in out {
                    self.send_s2c(ci, epoch, m, is_hello);
                }
            }
            Ev::Bus { ci, epoch, pkt } => {
                let Some((e, s)) = self.sessions.get_mut(&ci) else {
                    return;
                };
                if *e != epoch {
                    return;
                }
                let out = block_on(s.on_bus(pkt));
                for m in out {
                    self.send_s2c(ci, epoch, m, false);
                }
            }
            Ev::ToClient { ci, epoch, msg } => {
                if self.clients[ci].epoch != epoch || !self.clients[ci].online {
                    return;
                }
                self.trace_msg(ci, &msg);
                if matches!(msg, ServerMsg::GroupSnapshot { .. }) {
                    self.rep.covering += 1;
                }
                let now = self.now;
                let dbg_msg = if std::env::var("SIM_WATCH").is_ok() {
                    Some(msg.clone())
                } else {
                    None
                };
                self.clients[ci].core.on_server(msg, now);
                self.pump_client(ci);
                if let Ok(spec) = std::env::var("SIM_DESC")
                    && let Some((cw, id)) = spec.split_once(':')
                    && cw == format!("c{ci}")
                {
                    let id = Uuid::parse_str(id).unwrap_or_default();
                    let txt = self.clients[ci]
                        .core
                        .pool
                        .get(ModelKind::Issue, id)
                        .map(|r| match r.get("description") {
                            Some(Value::Bytes(b)) => richtext::to_plain(b),
                            _ => String::new(),
                        });
                    eprintln!(
                        "t={} c{ci} DESC {:?} cursor={} {}",
                        self.now,
                        txt,
                        self.clients[ci].core.cursor,
                        self.clients[ci].core.debug_key(ModelKind::Issue, id)
                    );
                }
                if let Ok(spec) = std::env::var("SIM_WATCH")
                    && let Some((cw, _)) = spec.split_once(':')
                    && cw == format!("c{ci}")
                {
                    let id = spec.split_once(':').unwrap().1;
                    let have = self.clients[ci]
                        .core
                        .pool
                        .all(ModelKind::Issue)
                        .any(|r| r.id.to_string().starts_with(id));
                    let full = Uuid::parse_str(id).unwrap_or(Uuid::nil());
                    if have && let Some(m) = &dbg_msg {
                        let t = format!("{m:?}");
                        eprintln!("   MSG {}", &t[..t.len().min(900)]);
                    }
                    eprintln!(
                        "t={} c{ci} WATCH has_issue={have} cursor={} {}",
                        self.now,
                        self.clients[ci].core.cursor,
                        self.clients[ci].core.debug_key(ModelKind::Issue, full)
                    );
                }
            }
        }
    }

    fn trace_msg(&self, ci: usize, msg: &ServerMsg) {
        let Ok(spec) = std::env::var("SIM_TRACE") else {
            return;
        };
        let hit = |id: &Uuid| id.to_string().contains(&spec);
        let (cli, _) = (ci, 0);
        match msg {
            ServerMsg::Delta(p) => {
                for a in p
                    .actions
                    .iter()
                    .filter(|a| hit(&a.model_id) || spec == "all")
                {
                    let extra = if a.action == Action::Covering {
                        format!(" {:?}", a.data)
                    } else {
                        String::new()
                    };
                    eprintln!(
                        "t={} c{cli} Delta({}..{}] {:?} {} {} groups={:?} data={:?}{extra}",
                        self.now,
                        p.from_sync_id,
                        p.to_sync_id,
                        a.action,
                        a.model.name(),
                        a.model_id,
                        a.groups,
                        a.data.keys().collect::<Vec<_>>()
                    );
                }
            }
            ServerMsg::GroupSnapshot {
                group,
                at_sync_id,
                rows,
                ..
            } => eprintln!(
                "t={} c{cli} GroupSnapshot g={group} at={at_sync_id} rows={} hit={}",
                self.now,
                rows.len(),
                rows.iter().any(|r| hit(&r.id))
            ),
            m @ (ServerMsg::Welcome { .. } | ServerMsg::Live { .. } | ServerMsg::Reject { .. }) => {
                eprintln!("t={} c{cli} {m:?}", self.now)
            }
            _ => {}
        }
    }

    // ---------- actors ----------
    fn pick<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            None
        } else {
            Some(v[self.rng.random_range(0..v.len())].clone())
        }
    }

    fn client_action(&mut self, ci: usize) {
        let now = self.now;
        let user = self.clients[ci].user;
        let roll = self.rng.random_range(0..100);
        let pool_issues: Vec<Row> = {
            let mut v: Vec<Row> = self.clients[ci]
                .core
                .pool
                .all(ModelKind::Issue)
                .cloned()
                .collect();
            v.sort_by_key(|r| r.id);
            v
        };
        let teams: Vec<Uuid> = {
            let mut v: Vec<Uuid> = self.clients[ci]
                .core
                .pool
                .all(ModelKind::Team)
                .map(|r| r.id)
                .collect();
            v.sort();
            v
        };
        let issue = self.pick(&pool_issues);
        let res = match roll {
            0..=17 => {
                let Some(team) = self.pick(&teams) else {
                    return;
                };
                let mut states: Vec<Uuid> = self.clients[ci]
                    .core
                    .pool
                    .by_index(ModelKind::WorkflowState, "team_id", team)
                    .map(|r| r.id)
                    .collect();
                states.sort();
                let Some(state) = self.pick(&states) else {
                    return;
                };
                let id = self.uuid();
                let last = pool_issues
                    .iter()
                    .filter(|r| r.id_field("team_id") == Some(team))
                    .map(|r| r.str("sort_key").to_string())
                    .max();
                let key = fracindex::between(last.as_deref(), None);
                let title = format!("issue {}", self.rng.random_range(0..10_000));
                let f = new_issue_fields(team, state, user, &title, &key);
                self.clients[ci].core.mutate(
                    vec![Op::Insert {
                        model: ModelKind::Issue,
                        id,
                        fields: f,
                    }],
                    now,
                )
            }
            18..=45 => {
                let Some(i) = issue else { return };
                let mut f = Fields::new();
                match self.rng.random_range(0..6) {
                    0 => f.insert(
                        "title".into(),
                        Value::Str(format!("title {}", self.rng.random_range(0..1000))),
                    ),
                    1 => f.insert("priority".into(), Value::Int(self.rng.random_range(0..5))),
                    2 => {
                        let team = i.id_field("team_id").unwrap();
                        let mut states: Vec<Uuid> = self.clients[ci]
                            .core
                            .pool
                            .by_index(ModelKind::WorkflowState, "team_id", team)
                            .map(|r| r.id)
                            .collect();
                        states.sort();
                        let Some(s) = self.pick(&states) else { return };
                        f.insert("state_id".into(), Value::Id(s))
                    }
                    3 => {
                        let mut users: Vec<Uuid> = self.clients[ci]
                            .core
                            .pool
                            .all(ModelKind::User)
                            .map(|r| r.id)
                            .collect();
                        users.sort();
                        let v = self
                            .pick(&users)
                            .filter(|_| self.rng.random_bool(0.8))
                            .map_or(Value::Null, Value::Id);
                        f.insert("assignee_id".into(), v)
                    }
                    4 => f.insert(
                        "estimate".into(),
                        if self.rng.random_bool(0.3) {
                            Value::Null
                        } else {
                            Value::Int(self.rng.random_range(0..9))
                        },
                    ),
                    _ => f.insert(
                        "due_date".into(),
                        Value::Int(self.rng.random_range(19000..20000)),
                    ),
                };
                if self.rng.random_bool(0.5) {
                    self.clients[ci]
                        .core
                        .mutate_coalesced(ModelKind::Issue, i.id, f, now)
                } else {
                    self.clients[ci].core.mutate(
                        vec![Op::Update {
                            model: ModelKind::Issue,
                            id: i.id,
                            fields: f,
                        }],
                        now,
                    )
                }
            }
            46..=53 => {
                let Some(i) = issue else { return };
                let team = i.id_field("team_id").unwrap();
                let mut siblings: Vec<String> = pool_issues
                    .iter()
                    .filter(|r| r.id_field("team_id") == Some(team) && r.id != i.id)
                    .map(|r| r.str("sort_key").to_string())
                    .collect();
                siblings.sort();
                let at = self.rng.random_range(0..=siblings.len());
                let a = if at == 0 {
                    None
                } else {
                    Some(siblings[at - 1].as_str())
                };
                let b = siblings.get(at).map(String::as_str);
                let key = fracindex::between(a, b);
                let mut f = Fields::new();
                f.insert("sort_key".into(), Value::Str(key));
                self.clients[ci].core.mutate(
                    vec![Op::Update {
                        model: ModelKind::Issue,
                        id: i.id,
                        fields: f,
                    }],
                    now,
                )
            }
            54..=57 => {
                let Some(i) = issue else { return };
                self.clients[ci].core.mutate(
                    vec![Op::Delete {
                        model: ModelKind::Issue,
                        id: i.id,
                    }],
                    now,
                )
            }
            58..=65 => {
                let Some(i) = issue else { return };
                let id = self.uuid();
                let c = Comment {
                    id,
                    team_id: i.id_field("team_id").unwrap(),
                    issue_id: i.id,
                    author_id: user,
                    body: LoroBytes(richtext::from_plain("hi")),
                    parent_id: None,
                    created_at: now,
                };
                self.clients[ci].core.mutate(
                    vec![Op::Insert {
                        model: ModelKind::Comment,
                        id,
                        fields: c.to_fields(),
                    }],
                    now,
                )
            }
            74..=77 => self.comment_action(ci, now),
            66..=73 => {
                let Some(i) = issue else { return };
                let cur = match i.get("description") {
                    Some(Value::Bytes(b)) => b.clone(),
                    _ => vec![],
                };
                let len = richtext::to_plain(&cur).chars().count();
                let pos = self.rng.random_range(0..=len);
                let (upd, _) =
                    richtext::edit(&cur, pos, 0, &format!("w{}", self.rng.random_range(0..100)));
                self.clients[ci].core.mutate(
                    vec![Op::LoroUpdate {
                        model: ModelKind::Issue,
                        id: i.id,
                        field: "description".into(),
                        update: upd,
                    }],
                    now,
                )
            }
            78..=83 => {
                let Some(i) = issue else { return };
                let id = self.uuid();
                let team = i.id_field("team_id");
                let l = Label {
                    id,
                    team_id: team.filter(|_| self.rng.random_bool(0.5)),
                    name: format!("label {}", self.rng.random_range(0..100)),
                    color: "#fff".into(),
                };
                let mut ids: Vec<Uuid> = i.ids("label_ids").to_vec();
                ids.push(id);
                let mut f = Fields::new();
                f.insert("label_ids".into(), Value::Ids(ids));
                self.clients[ci].core.mutate(
                    vec![
                        Op::Insert {
                            model: ModelKind::Label,
                            id,
                            fields: l.to_fields(),
                        },
                        Op::Update {
                            model: ModelKind::Issue,
                            id: i.id,
                            fields: f,
                        },
                    ],
                    now,
                )
            }
            84..=87 => {
                let Some(i) = issue else { return };
                if i.get("archived_at").is_some_and(|v| v.is_null()) {
                    self.clients[ci].core.mutate(
                        vec![Op::Archive {
                            model: ModelKind::Issue,
                            id: i.id,
                        }],
                        now,
                    )
                } else {
                    self.clients[ci].core.mutate(
                        vec![Op::Unarchive {
                            model: ModelKind::Issue,
                            id: i.id,
                        }],
                        now,
                    )
                }
            }
            92 => self.initiative_action(ci, now),
            88..=91 => {
                if self.rng.random_bool(0.6) {
                    self.clients[ci].core.undo(now)
                } else {
                    self.clients[ci].core.redo(now)
                };
                Ok(Uuid::nil())
            }
            95 => {
                // milestone churn: new project + milestone, link the issue (insert-or-update by deterministic id)
                let Some(i) = issue else { return };
                let (pid, mid) = (self.uuid(), self.uuid());
                let project = Project {
                    id: pid,
                    name: "sim project".into(),
                    summary: String::new(),
                    state: 1,
                    lead_id: None,
                    start_date: None,
                    target_date: None,
                    color: "#fff".into(),
                    archived_at: None,
                };
                let ms = Milestone {
                    id: mid,
                    project_id: pid,
                    name: "sim milestone".into(),
                    description: None,
                    target_date: None,
                    sort_key: fracindex::first(),
                    completed_at: None,
                };
                let link_id = issue_milestone_id(i.id);
                let exists = self.clients[ci]
                    .core
                    .pool
                    .get(ModelKind::IssueMilestone, link_id)
                    .is_some();
                let link_op = if exists {
                    let mut f = Fields::new();
                    f.insert("milestone_id".into(), Value::Id(mid));
                    Op::Update {
                        model: ModelKind::IssueMilestone,
                        id: link_id,
                        fields: f,
                    }
                } else {
                    let l = IssueMilestone {
                        id: link_id,
                        team_id: i.id_field("team_id").unwrap_or_default(),
                        issue_id: i.id,
                        milestone_id: Some(mid),
                    };
                    Op::Insert {
                        model: ModelKind::IssueMilestone,
                        id: link_id,
                        fields: l.to_fields(),
                    }
                };
                self.clients[ci].core.mutate(
                    vec![
                        Op::Insert {
                            model: ModelKind::Project,
                            id: pid,
                            fields: project.to_fields(),
                        },
                        Op::Insert {
                            model: ModelKind::Milestone,
                            id: mid,
                            fields: ms.to_fields(),
                        },
                        link_op,
                    ],
                    now,
                )
            }
            94 => {
                // server-side rejection: a child row claiming another team than its issue
                let Some(i) = issue else { return };
                let team = i.id_field("team_id");
                let Some(other) = teams.iter().copied().find(|t| Some(*t) != team) else {
                    return;
                };
                let id = self.uuid();
                let c = Comment {
                    id,
                    team_id: other,
                    issue_id: i.id,
                    author_id: user,
                    body: LoroBytes(richtext::from_plain("planted")),
                    parent_id: None,
                    created_at: now,
                };
                self.clients[ci].core.mutate(
                    vec![Op::Insert {
                        model: ModelKind::Comment,
                        id,
                        fields: c.to_fields(),
                    }],
                    now,
                )
            }
            93 => {
                // server-side rejection: dangling reference
                let Some(i) = issue else { return };
                let mut f = Fields::new();
                let bogus = self.uuid();
                f.insert("state_id".into(), Value::Id(bogus));
                self.clients[ci].core.mutate(
                    vec![Op::Update {
                        model: ModelKind::Issue,
                        id: i.id,
                        fields: f,
                    }],
                    now,
                )
            }
            96..=98 => {
                let Some(i) = issue else { return };
                self.react(ci, &i, now)
            }
            _ => {
                // an API/agent actor writes directly through the pipeline
                let Some(i) = issue else { return };
                let mut f = Fields::new();
                f.insert("priority".into(), Value::Int(self.rng.random_range(0..5)));
                let t = tx(vec![Op::Update {
                    model: ModelKind::Issue,
                    id: i.id,
                    fields: f,
                }]);
                let _ = block_on(self.engine.mutate(&self.ctx(ci), t));
                self.route_bus();
                Ok(Uuid::nil())
            }
        };
        let _ = res; // client-side validation errors are expected for some random edits
        self.pump_client(ci);
    }

    /// Toggle a reaction on `issue` or one of its comments, from this device or from a second
    /// one of the same user (straight through the pipeline); sometimes delete the comment.
    fn react(&mut self, ci: usize, issue: &Row, now: i64) -> Result<Uuid, ValidationError> {
        let user = self.clients[ci].user;
        let mut comments: Vec<Uuid> = self.clients[ci]
            .core
            .pool
            .by_index(ModelKind::Comment, "issue_id", issue.id)
            .map(|r| r.id)
            .collect();
        comments.sort();
        let comment = self.pick(&comments).filter(|_| self.rng.random_bool(0.6));
        if let Some(id) = comment
            && self.rng.random_bool(0.08)
        {
            let delete = Op::Delete {
                model: ModelKind::Comment,
                id,
            };
            return self.clients[ci].core.mutate(vec![delete], now);
        }
        // A tiny alphabet so devices collide often.
        let emoji = if self.rng.random_bool(0.7) {
            "👍"
        } else {
            "🎉"
        };
        let id = reaction_id(user, issue.id, comment, emoji);
        let add = Op::Insert {
            model: ModelKind::Reaction,
            id,
            fields: Reaction {
                id,
                team_id: issue.id_field("team_id").unwrap_or_default(),
                issue_id: issue.id,
                comment_id: comment,
                user_id: user,
                emoji: emoji.into(),
                created_at: now,
            }
            .to_fields(),
        };
        let remove = Op::Delete {
            model: ModelKind::Reaction,
            id,
        };
        if self.rng.random_bool(0.35) {
            let op = if self.rng.random_bool(0.5) {
                add
            } else {
                remove
            };
            let _ = block_on(self.engine.mutate(&self.ctx(ci), tx(vec![op])));
            self.route_bus();
            return Ok(Uuid::nil());
        }
        let here = self.clients[ci].core.pool.get(ModelKind::Reaction, id);
        let op = if here.is_some() { remove } else { add };
        self.clients[ci].core.mutate(vec![op], now)
    }

    fn membership_change(&mut self) {
        // The owner flips a user's membership in team B.
        let n = self.clients.len();
        if n < 3 {
            return;
        }
        let ci = self.rng.random_range(1..n);
        let user = self.clients[ci].user;
        let mid = Uuid::new_v5(&NS, format!("{}/member/{}", self.team_b, user).as_bytes());
        let owner = user_ctx(self.world.ws, self.world.owner);
        let present = block_on(
            self.engine
                .store
                .get(self.world.ws, ModelKind::Membership, mid),
        )
        .unwrap()
        .is_some();
        let op = if present {
            Op::Delete {
                model: ModelKind::Membership,
                id: mid,
            }
        } else {
            Op::Insert {
                model: ModelKind::Membership,
                id: mid,
                fields: Membership {
                    id: mid,
                    user_id: user,
                    team_id: Some(self.team_b),
                    role: ROLE_MEMBER,
                }
                .to_fields(),
            }
        };
        let _ = block_on(self.engine.mutate(&owner, tx(vec![op])));
        self.route_bus();
    }

    fn crash(&mut self, ci: usize) {
        if std::env::var("SIM_TRACE").is_ok() {
            eprintln!("t={} c{ci} CRASH", self.now);
        }
        self.rep.crashes += 1;
        self.disconnect(ci);
        let c = &mut self.clients[ci];
        let mut core = ClientCore::new(
            self.world.ws,
            c.user,
            Uuid::from_u128(ci as u128 + 1000 + c.epoch as u128),
        );
        core.set_ping_interval(300);
        let seed = (ci as u64) << 32 | c.epoch;
        let mut r = ChaCha8Rng::seed_from_u64(seed ^ 0x5eed);
        core.set_id_gen(move || Uuid::from_u128(r.random::<u128>() | (7u128 << 76)));
        // unflushed batches are lost with the process
        c.unflushed.clear();
        let outbox = c.disk.outbox.clone();
        core.hydrate(
            c.disk.rows.values().cloned().collect(),
            c.disk.cursor,
            c.disk.groups.clone(),
            outbox,
        );
        c.core = core;
        c.reconnect_at = self.now + 50;
    }

    fn tick(&mut self) {
        let n = self.clients.len();
        if self.rng.random_bool(0.35) {
            let ci = self.rng.random_range(0..n);
            // read-only guests also try to write: they will be rejected by the server
            self.client_action(ci);
        }
        if self.chaos {
            if self.rng.random_bool(self.p.p_partition) {
                let ci = self.rng.random_range(0..n);
                let dur = self.rng.random_range(100..2500);
                self.clients[ci].partitioned_until = self.now + dur;
                self.clients[ci].detect_at = self.now + self.rng.random_range(20..400);
                self.rep.partitions += 1;
            }
            if self.rng.random_bool(self.p.p_crash) {
                let ci = self.rng.random_range(0..n);
                self.crash(ci);
            }
            if self.rng.random_bool(self.p.p_member) {
                self.membership_change();
            }
        }
        for ci in 0..n {
            let (online, reconnect_at, part, conn, connected_at) = {
                let c = &self.clients[ci];
                (
                    c.online,
                    c.reconnect_at,
                    c.partitioned_until,
                    c.core.conn,
                    c.connected_at,
                )
            };
            if online && self.clients[ci].detect_at > 0 && self.now >= self.clients[ci].detect_at {
                self.clients[ci].detect_at = 0;
                self.disconnect(ci); // heartbeat timeout: the socket is closed on both ends
                let _ = (part, connected_at);
            } else if online && conn != Conn::Live && self.now - connected_at > 2000 {
                self.disconnect(ci);
            } else if !online && self.now >= reconnect_at && self.now >= part {
                self.connect(ci);
            }
            if self.rng.random_bool(0.1) {
                let c = &mut self.clients[ci];
                let batches = std::mem::take(&mut c.unflushed);
                for b in batches {
                    c.disk.apply(&b);
                }
            }
            let now = self.now;
            self.clients[ci].core.tick(now);
            if online {
                self.pump_client(ci);
            }
        }
    }

    fn run_events_until(&mut self, t: i64) {
        while let Some(Reverse((at, seq))) = self.heap.peek().copied() {
            if at > t {
                break;
            }
            self.heap.pop();
            if let Some(ev) = self.events.remove(&seq) {
                self.now = self.now.max(at);
                self.handle(ev);
            }
        }
        self.now = self.now.max(t);
    }

    fn settled(&self) -> bool {
        let last = block_on(self.store.last_sync_id(self.world.ws)).unwrap();
        self.heap.is_empty()
            && self.clients.iter().all(|c| {
                c.online
                    && c.core.conn == Conn::Live
                    && c.core.is_quiescent()
                    && c.core.cursor == last
            })
    }

    fn verify(&mut self) -> Result<(), String> {
        for ci in 0..self.clients.len() {
            let ctx = self.ctx(ci);
            let (sid, _groups, mut expect) =
                block_on(self.engine.bootstrap(&ctx)).map_err(|e| e.to_string())?;
            expect.sort_by_key(|r| (r.model, r.id));
            let got = self.clients[ci].core.pool.dump();
            if self.clients[ci].core.cursor != sid {
                return Err(format!(
                    "client {ci} cursor {} != server {sid}",
                    self.clients[ci].core.cursor
                ));
            }
            if got.len() != expect.len() {
                let missing: Vec<_> = expect
                    .iter()
                    .filter(|r| !got.iter().any(|g| g.id == r.id && g.model == r.model))
                    .map(|r| (r.model.name(), r.id))
                    .take(5)
                    .collect();
                let extra: Vec<_> = got
                    .iter()
                    .filter(|g| !expect.iter().any(|r| g.id == r.id && g.model == r.model))
                    .map(|r| (r.model.name(), r.id))
                    .take(5)
                    .collect();
                let dbg: Vec<String> = got
                    .iter()
                    .filter(|g| !expect.iter().any(|r| g.id == r.id && g.model == r.model))
                    .take(3)
                    .map(|g| self.clients[ci].core.debug_key(g.model, g.id))
                    .collect();
                return Err(format!(
                    "client {ci} ({} role {}): {} rows vs server {}; missing {missing:?} extra {extra:?} {dbg:?}",
                    self.clients[ci].user,
                    self.clients[ci].role,
                    got.len(),
                    expect.len()
                ));
            }
            for (g, e) in got.iter().zip(&expect) {
                if !rows_equal(g, e) {
                    let diff: Vec<String> = e
                        .fields
                        .iter()
                        .filter(|(k, v)| match (g.fields.get(*k), v) {
                            (Some(Value::Bytes(x)), Value::Bytes(y)) => {
                                richtext::to_plain(x) != richtext::to_plain(y)
                            }
                            (a, b) => a != Some(*b),
                        })
                        .map(|(k, v)| {
                            let show = |x: &Value| {
                                if let Value::Bytes(b) = x {
                                    Value::Str(richtext::to_plain(b))
                                } else {
                                    x.clone()
                                }
                            };
                            format!(
                                "{k}: client={:?} server={:?}",
                                g.fields.get(k).map(show),
                                show(v)
                            )
                        })
                        .collect();
                    return Err(format!(
                        "client {ci}: row mismatch for {} {} groups {:?}/{:?} diff [{}]",
                        e.model.name(),
                        e.id,
                        g.groups,
                        e.groups,
                        diff.join("; ")
                    ));
                }
            }
            self.rep.rows = self.rep.rows.max(got.len());
            self.verify_reactions(&expect)?;
            self.verify_initiatives(&expect)?;
            self.verify_comment_edits(&expect)?;
            self.verify_child_teams()?;
        }
        self.verify_nothing_to_repair()
    }
}

impl Sim {
    /// Every row hanging off an issue is visible to exactly that issue's team.
    fn verify_child_teams(&self) -> Result<(), String> {
        let rows = block_on(self.store.dump(self.world.ws));
        let team_of: HashMap<Uuid, Option<Uuid>> = rows
            .iter()
            .filter(|r| r.model == ModelKind::Issue)
            .map(|r| (r.id, r.id_field("team_id")))
            .collect();
        for r in &rows {
            // Notifications point at an issue but belong to a user.
            if r.model == ModelKind::Notification {
                continue;
            }
            let Some(issue) = r.id_field("issue_id") else {
                continue;
            };
            if team_of.get(&issue) != Some(&r.id_field("team_id")) {
                return Err(format!(
                    "{} {} is not in the team of its issue",
                    r.model.name(),
                    r.id
                ));
            }
        }
        Ok(())
    }

    /// The maintenance repair finds nothing in data the current server wrote. Membership churn
    /// is the exception: a notification outlives its recipient's access.
    fn verify_nothing_to_repair(&self) -> Result<(), String> {
        let ws = self.world.ws;
        let report =
            block_on(self.engine.repair_integrity(ws, false)).map_err(|e| e.to_string())?;
        let wrong =
            report.findings.iter().chain(&report.unfixable).find(|f| {
                (f.model, f.problem) != (ModelKind::Notification, UNREADABLE_NOTIFICATION)
            });
        match wrong {
            Some(f) => Err(format!("repair would touch healthy data: {f:?}")),
            None => Ok(()),
        }
    }

    /// No reaction outlives its issue or comment, and each is the one row of its toggle.
    fn verify_reactions(&self, rows: &[Row]) -> Result<(), String> {
        let has = |model, id: Uuid| rows.iter().any(|r| r.model == model && r.id == id);
        for r in rows.iter().filter(|r| r.model == ModelKind::Reaction) {
            let Some(x) = r.to_entity::<Reaction>() else {
                return Err(format!("undecodable reaction {}", r.id));
            };
            if !has(ModelKind::Issue, x.issue_id)
                || x.comment_id.is_some_and(|c| !has(ModelKind::Comment, c))
            {
                return Err(format!("reaction {} outlived its target", r.id));
            }
            if x.id != reaction_id(x.user_id, x.issue_id, x.comment_id, &x.emoji) {
                return Err(format!("reaction {} has a foreign id", r.id));
            }
        }
        Ok(())
    }
}

/// Rows are equal when scalar fields match exactly and rich-text fields hold the same text
/// (Loro snapshot bytes may differ between replicas for logically identical documents).
fn rows_equal(a: &Row, b: &Row) -> bool {
    if (a.model, a.id, &a.groups) != (b.model, b.id, &b.groups) || a.fields.len() != b.fields.len()
    {
        return false;
    }
    a.fields.iter().all(|(k, v)| match (v, b.fields.get(k)) {
        (Value::Bytes(x), Some(Value::Bytes(y))) => richtext::to_plain(x) == richtext::to_plain(y),
        (v, Some(w)) => v == w,
        _ => false,
    })
}

fn setup(seed: u64) -> Sim {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let capture = CaptureBus::default();
    let store = MemStore::new();
    let engine = Arc::new(Engine::new(
        Arc::new(store.clone()),
        Arc::new(capture.clone()),
        Arc::new(ManualClock::default()),
    ));
    let uuid = |rng: &mut ChaCha8Rng| Uuid::from_u128(rng.random::<u128>() | (7u128 << 76));
    let ws = uuid(&mut rng);
    let owner = uuid(&mut rng);
    let world = block_on(create_world(&engine, ws, owner));
    let team_b = uuid(&mut rng);
    let ownerctx = user_ctx(ws, owner);
    let r = block_on(engine.mutate(
        &ownerctx,
        tx(default_team_ops(team_b, "Design", "DES", 0, &[owner])),
    ))
    .unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }));
    let states_b = (0..5)
        .map(|i| Uuid::new_v5(&NS, format!("{team_b}/state/{i}").as_bytes()))
        .collect();

    let n = rng.random_range(2..=20usize);
    let mut users = vec![(owner, ROLE_OWNER, vec![world.team, team_b])];
    for i in 1..n {
        let id = uuid(&mut rng);
        let (role, teams) = match i % 5 {
            0 => (ROLE_GUEST, vec![world.team]),
            1 => (ROLE_MEMBER, vec![world.team]),
            2 => (ROLE_MEMBER, vec![world.team, team_b]),
            3 => (ROLE_ADMIN, vec![team_b]),
            _ => (ROLE_MEMBER, vec![]),
        };
        block_on(add_user(
            &engine,
            &world,
            id,
            &format!("user{i}"),
            role,
            &teams,
        ));
        users.push((id, role, teams));
    }
    capture.0.lock().clear();
    let chaos_level = rng.random_range(0..4);
    let p = Params {
        delay_max: rng.random_range(2..40),
        p_dup: [0.0, 0.02, 0.05, 0.1][chaos_level],
        p_reorder: [0.0, 0.05, 0.2, 0.4][chaos_level],
        p_reset: [0.0, 0.0005, 0.002, 0.006][chaos_level],
        p_bus_drop: [0.0, 0.05, 0.2, 0.4][chaos_level],
        p_partition: [0.0, 0.001, 0.003, 0.006][chaos_level],
        p_crash: [0.0, 0.0005, 0.002, 0.004][chaos_level],
        p_member: [0.0, 0.003, 0.01, 0.02][chaos_level],
    };
    let clients = users
        .into_iter()
        .enumerate()
        .map(|(i, (u, role, teams))| {
            let mut core = ClientCore::new(ws, u, Uuid::from_u128(i as u128 + 1));
            core.set_ping_interval(300);
            let mut r = ChaCha8Rng::seed_from_u64(seed.wrapping_mul(1_000_003) ^ i as u64);
            core.set_id_gen(move || Uuid::from_u128(r.random::<u128>() | (7u128 << 76)));
            SimClient {
                user: u,
                role,
                core,
                disk: Disk::default(),
                unflushed: vec![],
                epoch: 0,
                online: false,
                connected_at: 0,
                reconnect_at: 0,
                partitioned_until: 0,
                detect_at: 0,
                last_c2s: 0,
                s2c_floor: 0,
                team_ids: teams,
            }
        })
        .collect();
    Sim {
        rng,
        engine,
        store,
        capture,
        clients,
        heap: BinaryHeap::new(),
        events: HashMap::new(),
        seq: 0,
        now: 1_000,
        sessions: BTreeMap::new(),
        world,
        team_b,
        states_b,
        p,
        chaos: true,
        comments: Default::default(),
        rep: Report {
            seed,
            ..Default::default()
        },
    }
}

/// Run one seed. `Err` carries a message that includes the seed for exact reproduction.
pub fn run_seed(seed: u64, ticks: u64) -> Result<Report, String> {
    model::richtext::seed_peer_ids(seed);
    let mut sim = setup(seed);
    sim.rep.clients = sim.clients.len();
    let _ = (
        &sim.states_b,
        sim.clients.iter().map(|c| c.team_ids.len()).sum::<usize>(),
    );
    for t in 0..ticks {
        sim.now += 2;
        let now = sim.now;
        sim.run_events_until(now);
        sim.tick();
        sim.rep.ticks = t + 1;
    }
    // Heal: faults off, partitions over; then let everything drain.
    sim.chaos = false;
    for ci in 0..sim.clients.len() {
        sim.clients[ci].partitioned_until = 0;
        if sim.clients[ci].detect_at > 0 {
            // the partition killed the socket; the heartbeat would have noticed
            sim.clients[ci].detect_at = 0;
            if sim.clients[ci].online {
                sim.disconnect(ci);
            }
        }
    }
    let mut guard = 0u32;
    loop {
        sim.now += 2;
        let now = sim.now;
        sim.run_events_until(now);
        // quiet ticks: no new random actions, only connection upkeep and flushes
        for ci in 0..sim.clients.len() {
            let (online, reconnect_at, conn, connected_at) = {
                let c = &sim.clients[ci];
                (c.online, c.reconnect_at, c.core.conn, c.connected_at)
            };
            if !online && sim.now >= reconnect_at {
                sim.connect(ci);
            } else if online && conn != Conn::Live && sim.now - connected_at > 2000 {
                sim.disconnect(ci);
            }
            sim.clients[ci].core.tick(now);
            if sim.clients[ci].online {
                sim.pump_client(ci);
            }
        }
        if sim.settled() {
            break;
        }
        guard += 1;
        if guard > 60_000 {
            let last = block_on(sim.store.last_sync_id(sim.world.ws)).unwrap();
            let diag: Vec<String> = sim
                .clients
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    format!(
                        "c{i}: online={} conn={:?} cursor={} pending={} quiescent={}",
                        c.online,
                        c.core.conn,
                        c.core.cursor,
                        c.core.pending_count(),
                        c.core.is_quiescent()
                    )
                })
                .collect();
            return Err(format!(
                "seed {seed}: did not settle (server last_sync_id {last}, heap {}):\n{}",
                sim.heap.len(),
                diag.join("\n")
            ));
        }
    }
    sim.verify().map_err(|e| format!("seed {seed}: {e}"))?;
    Ok(sim.rep)
}
