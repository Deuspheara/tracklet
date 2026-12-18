//! Per-connection logic, independent of the transport (WebSocket gateway and simulation share it).
//!
//! Lifecycle: the gateway subscribes to the workspace subject *first*, then calls
//! [`Session::hello`] (catch-up from the log), then feeds bus packets to [`Session::on_bus`].
//! Packets already covered by catch-up are dropped; holes (lost bus messages) are filled
//! from the log. Clients additionally detect holes themselves and request ranges.
use crate::engine::{AuthCtx, Engine};
use model::*;
use protocol::*;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

pub struct Session {
    engine: Arc<Engine>,
    pub ctx: AuthCtx,
    pub groups: Vec<Uuid>,
    /// What this client can decode: older builds are never sent newer models.
    schema: ClientSchema,
    /// Actions for a gained group at or below its floor are covered by the group snapshot.
    floors: HashMap<Uuid, i64>,
    /// Highest sync_id delivered (or covered) so far.
    sent_to: i64,
    /// Highest Covering action already applied: each one grants (and snapshots) exactly once,
    /// whether it reached us through the live path or a client Range request.
    covering_applied: i64,
    /// Team of each issue seen in presence messages (an issue never changes team).
    issue_teams: HashMap<Uuid, Uuid>,
}

/// `pkt` without the actions the client cannot decode (its sync-id range is kept, so the cursor
/// still advances over them).
pub fn understood(mut pkt: Packet, schema: ClientSchema) -> Packet {
    pkt.actions.retain(|a| schema.understands(a.model, &a.data));
    pkt
}

fn reject(reason: RejectReason) -> Vec<ServerMsg> {
    vec![ServerMsg::Reject {
        reason,
        min_protocol_version: PROTOCOL_VERSION,
    }]
}

impl Session {
    pub async fn hello(
        engine: Arc<Engine>,
        ctx: AuthCtx,
        hello: &ClientMsg,
    ) -> Result<(Session, Vec<ServerMsg>), Vec<ServerMsg>> {
        let ClientMsg::Hello {
            protocol_version,
            schema_hash,
            last_sync_id,
            ..
        } = hello
        else {
            return Err(reject(RejectReason::Unauthorized));
        };
        if *protocol_version != PROTOCOL_VERSION {
            return Err(reject(RejectReason::ProtocolMismatch));
        }
        let Some(schema) = ClientSchema::of_hash(*schema_hash) else {
            return Err(reject(RejectReason::SchemaMismatch));
        };
        let p = engine
            .principal(&ctx)
            .await
            .map_err(|_| reject(RejectReason::Unauthorized))?;
        if p.role.is_none() && !ctx.system {
            return Err(reject(RejectReason::Unauthorized));
        }
        let store = &engine.store;
        let ws = ctx.workspace_id;
        let internal = |_| reject(RejectReason::Unauthorized);
        let min = store.min_retained(ws).await.map_err(internal)?;
        let server = store.last_sync_id(ws).await.map_err(internal)?;
        // A client with no history always bootstraps (cheaper than replaying the whole log, and
        // the log may contain access changes it cannot interpret).
        if *last_sync_id < min || *last_sync_id > server || (*last_sync_id == 0 && server > 0) {
            return Err(reject(RejectReason::NeedBootstrap));
        }
        // A membership change in the missed range would require group-aware replay.
        // Re-bootstrapping is always correct and rare, so do that.
        let packets = engine
            .range(&ctx, &p.groups, *last_sync_id, server)
            .await
            .map_err(|_| reject(RejectReason::NeedBootstrap))?;
        let me = ctx.user_id;
        let covered = packets.iter().flat_map(|p| &p.actions).any(|a| {
            a.action == Action::Covering && a.data.get("user_id").and_then(Value::as_id) == Some(me)
        });
        if covered {
            return Err(reject(RejectReason::NeedBootstrap));
        }
        let mut out = vec![ServerMsg::Welcome {
            server_sync_id: server,
            sync_groups: p.groups.clone(),
            min_retained_sync_id: min,
            user_id: me,
        }];
        out.extend(
            packets
                .into_iter()
                .map(|p| ServerMsg::Delta(understood(p, schema))),
        );
        out.push(ServerMsg::Live { sync_id: server });
        Ok((
            Session {
                engine,
                ctx,
                groups: p.groups,
                schema,
                floors: HashMap::new(),
                sent_to: server,
                covering_applied: server,
                issue_teams: HashMap::new(),
            },
            out,
        ))
    }

    /// Whether this connection may announce, or be told about, presence on `p`'s issue.
    /// Presence is not a row, so gateways ask here instead of filtering by sync group.
    pub async fn may_see_presence(&mut self, p: &Presence) -> bool {
        let Some(issue) = p.issue_id else { return true };
        let team = match self.issue_teams.get(&issue) {
            Some(t) => *t,
            None => {
                let ws = self.ctx.workspace_id;
                let row = self.engine.store.get(ws, ModelKind::Issue, issue).await;
                let Some(t) = row.ok().flatten().and_then(|r| r.id_field("team_id")) else {
                    return false;
                };
                self.issue_teams.insert(issue, t);
                t
            }
        };
        self.groups.contains(&team)
    }

    fn visible(&self, a: &SyncAction) -> bool {
        self.schema.understands(a.model, &a.data)
            && a.groups.iter().any(|g| {
                self.groups.contains(g) && a.sync_id > self.floors.get(g).copied().unwrap_or(0)
            })
    }

    /// Handle a packet from the bus. Returns messages for the client.
    pub async fn on_bus(&mut self, pkt: Packet) -> Vec<ServerMsg> {
        if pkt.to_sync_id <= self.sent_to {
            return vec![];
        }
        let mut out = vec![];
        if pkt.from_sync_id > self.sent_to {
            // The bus dropped something: fill the hole from the log.
            metrics::counter!("tracklet_gap_repairs_total").increment(1);
            match self
                .engine
                .range(
                    &self.ctx,
                    &self.groups.clone(),
                    self.sent_to,
                    pkt.from_sync_id,
                )
                .await
            {
                Ok(ps) => {
                    for p in ps {
                        out.extend(self.deliver(p).await);
                    }
                }
                Err(e) => tracing::warn!(error = %e, "server-side gap fill failed"),
            }
        }
        out.extend(self.deliver(pkt).await);
        out
    }

    async fn deliver(&mut self, pkt: Packet) -> Vec<ServerMsg> {
        let from = self.sent_to;
        self.sent_to = self.sent_to.max(pkt.to_sync_id);
        let actions: Vec<SyncAction> = pkt
            .actions
            .into_iter()
            .filter(|a| self.visible(a))
            .collect();
        let me = self.ctx.user_id;
        let has_covering = actions.iter().any(|a| {
            a.action == Action::Covering && a.data.get("user_id").and_then(Value::as_id) == Some(me)
        });
        let covering_actions: Vec<SyncAction> = if has_covering {
            actions.clone()
        } else {
            vec![]
        };
        let mut out = vec![ServerMsg::Delta(Packet {
            from_sync_id: from,
            to_sync_id: pkt.to_sync_id,
            actions,
        })];
        if has_covering {
            out.extend(self.apply_covering(&covering_actions).await);
        }
        out
    }

    /// Apply Covering actions in log order, using *their* gained/lost lists (not the current
    /// membership: a later change may already be committed, and collapsing "lost then regained"
    /// would skip the snapshot the client needs). Snapshots are only shipped for groups the user
    /// still holds right now; the client discards the rest when the later Covering action lands.
    async fn apply_covering(&mut self, actions: &[SyncAction]) -> Vec<ServerMsg> {
        let me = self.ctx.user_id;
        let current = self
            .engine
            .principal(&self.ctx)
            .await
            .map(|p| p.groups)
            .unwrap_or_default();
        let mut out = vec![];
        let done = self.covering_applied;
        for a in actions.iter().filter(|a| {
            a.action == Action::Covering
                && a.sync_id > done
                && a.data.get("user_id").and_then(Value::as_id) == Some(me)
        }) {
            self.covering_applied = self.covering_applied.max(a.sync_id);
            let lost = a
                .data
                .get("lost")
                .and_then(Value::as_ids)
                .unwrap_or(&[])
                .to_vec();
            let gained = a
                .data
                .get("gained")
                .and_then(Value::as_ids)
                .unwrap_or(&[])
                .to_vec();
            self.groups.retain(|g| !lost.contains(g));
            self.floors.retain(|g, _| !lost.contains(g));
            for g in gained {
                if !self.groups.contains(&g) {
                    self.groups.push(g);
                }
                if !current.contains(&g) {
                    continue;
                }
                match self
                    .engine
                    .store
                    .snapshot(self.ctx.workspace_id, &[g])
                    .await
                {
                    Ok((at, mut rows)) => {
                        rows.retain(|r| self.schema.understands(r.model, &r.fields));
                        self.floors.insert(g, at);
                        out.push(ServerMsg::GroupSnapshot {
                            group: g,
                            at_sync_id: at,
                            covering_sync_id: a.sync_id,
                            rows,
                        });
                    }
                    Err(e) => tracing::error!(error = %e, "group snapshot failed"),
                }
            }
        }
        self.groups.sort();
        out
    }

    /// Queue a transaction for group commit *now* and return the future of its replies.
    /// Gateways call this for every received `Tx` and await the futures in order, so a burst of
    /// pipelined transactions reaches the engine queue together instead of one at a time.
    pub fn submit_tx(
        &self,
        tx: Transaction,
    ) -> impl std::future::Future<Output = Vec<ServerMsg>> + Send + 'static {
        self.submit_tx_held(tx, Box::new(()))
    }

    /// [`Session::submit_tx`] with [`Engine::submit_held`].
    pub fn submit_tx_held(
        &self,
        tx: Transaction,
        held: crate::engine::Held,
    ) -> impl std::future::Future<Output = Vec<ServerMsg>> + Send + 'static {
        let tx_id = tx.tx_id;
        let pending = self.engine.submit_held(&self.ctx, tx, held);
        async move {
            match pending.wait().await {
                Ok(r) => vec![r],
                Err(crate::engine::EngineError::BadRequest(e)) => {
                    vec![ServerMsg::Nack { tx_id, error: e }]
                }
                Err(crate::engine::EngineError::Denied(e)) => vec![ServerMsg::Nack {
                    tx_id,
                    error: e.to_string(),
                }],
                Err(e) => {
                    tracing::error!(error = %e, "mutation failed (client will retry)");
                    vec![]
                }
            }
        }
    }

    pub async fn on_client(&mut self, msg: ClientMsg) -> Vec<ServerMsg> {
        match msg {
            ClientMsg::Tx(tx) => self.submit_tx(tx).await,
            ClientMsg::Range {
                from_exclusive,
                to_inclusive,
            } => {
                match self
                    .engine
                    .range(
                        &self.ctx,
                        &self.groups.clone(),
                        from_exclusive,
                        to_inclusive,
                    )
                    .await
                {
                    Ok(ps) => {
                        // Access changes the live path has not delivered yet must still grant
                        // their snapshot, or the group would stay empty on this client.
                        let undelivered: Vec<SyncAction> = ps
                            .iter()
                            .flat_map(|p| p.actions.iter())
                            .filter(|a| a.action == Action::Covering && a.sync_id > self.sent_to)
                            .cloned()
                            .collect();
                        let schema = self.schema;
                        let mut out: Vec<ServerMsg> = ps
                            .into_iter()
                            .map(|p| ServerMsg::Delta(understood(p, schema)))
                            .collect();
                        if !undelivered.is_empty() {
                            out.extend(self.apply_covering(&undelivered).await);
                        }
                        out
                    }
                    Err(_) => reject(RejectReason::NeedBootstrap),
                }
            }
            ClientMsg::Ping(n) => {
                let mut out = vec![ServerMsg::Pong(n)];
                if let Ok(sync_id) = self.engine.store.last_sync_id(self.ctx.workspace_id).await {
                    out.push(ServerMsg::Tip { sync_id });
                }
                out
            }
            ClientMsg::Presence(p) => vec![ServerMsg::Presence(p)], // gateway fans this out via NATS core
            ClientMsg::Hello { .. } => vec![],
        }
    }
}
