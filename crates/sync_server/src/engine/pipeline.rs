//! One storage transaction for a batch: apply, commit, publish.
//!
//! Owns: `run_batch`, `try_batch`, `apply_one`, `reply`, `announce`, `subject`.
//! Must not: publish before the commit.
use super::*;

fn reply(tx_id: Uuid, r: &StoredTx) -> ServerMsg {
    if r.ok {
        ServerMsg::Ack {
            tx_id,
            sync_id: r.sync_id,
        }
    } else {
        ServerMsg::Nack {
            tx_id,
            error: r.error.clone().unwrap_or_default(),
        }
    }
}

impl Engine {
    /// Publish what maintenance appended after `last`, in packets (best-effort, as for a
    /// client's change: gap repair delivers what the bus loses).
    pub(crate) async fn announce(&self, ws: Uuid, last: i64, actions: &[SyncAction]) {
        /// Actions per published packet.
        const PACKET: usize = 500;
        let mut from = last;
        for chunk in actions.chunks(PACKET) {
            let to = chunk.last().map_or(from, |a| a.sync_id);
            let packet = Packet {
                from_sync_id: from,
                to_sync_id: to,
                actions: chunk.to_vec(),
            };
            from = to;
            match self.codec.encode(&packet) {
                Ok(bytes) => {
                    if let Err(e) = self.bus.publish(&Self::subject(ws), bytes).await {
                        tracing::warn!(error = %e, "bus publish failed; clients will repair the gap");
                    }
                }
                Err(e) => tracing::error!(error = %e, "encode packet"),
            }
        }
    }

    pub fn subject(ws: Uuid) -> String {
        bus::workspace_subject(ws)
    }

    pub(super) async fn run_batch(&self, ws: Uuid, jobs: Vec<Job>) {
        let span = tracing::info_span!(
            "sync.batch",
            workspace = %ws,
            size = jobs.len(),
            from_sync_id = tracing::field::Empty,
            to_sync_id = tracing::field::Empty,
        );
        metrics::histogram!("tracklet_batch_size").record(jobs.len() as f64);
        async {
            match self.try_batch(ws, &jobs).await {
                Ok(replies) => {
                    for (job, r) in jobs.into_iter().zip(replies) {
                        let _ = job.reply.send(Ok(r));
                    }
                }
                // A storage failure aborted the whole storage transaction. Retry the members
                // alone so one poisonous transaction cannot fail its neighbours.
                Err(e) if jobs.len() > 1 => {
                    tracing::warn!(error = %e, "batch failed; retrying transactions individually");
                    for job in jobs {
                        let one = std::slice::from_ref(&job);
                        match self.try_batch(ws, one).await {
                            Ok(mut r) => {
                                let _ = job.reply.send(Ok(r.remove(0)));
                            }
                            Err(e) => {
                                let _ = job.reply.send(Err(e.into()));
                            }
                        }
                    }
                }
                Err(e) => {
                    let _ = jobs.into_iter().next().map(|j| j.reply.send(Err(e.into())));
                }
            }
        }
        .instrument(span)
        .await
    }

    /// One storage transaction for `jobs`: lock, apply each under its own savepoint, commit,
    /// publish one packet. Returns one reply per job, in order.
    async fn try_batch(&self, ws: Uuid, jobs: &[Job]) -> Result<Vec<ServerMsg>, StoreError> {
        let mut st = self.store.begin(ws).await?;
        let last = st.lock().await?;
        let ids: Vec<Uuid> = jobs.iter().map(|j| j.tx.tx_id).collect();
        st.prefetch_tx_results(&ids).await?;
        let mut cursor = last;
        let mut drafts: Vec<SyncAction> = vec![];
        let mut replies = Vec::with_capacity(jobs.len());
        let mut accepted = 0u64;
        let mut rejected = 0u64;
        for job in jobs {
            let span = tracing::info_span!(
                "sync.mutate",
                tx_id = %job.tx.tx_id,
                workspace = %ws,
                ops = job.tx.ops.len(),
                sync_id = tracing::field::Empty,
            );
            let r = self
                .apply_one(&mut *st, ws, job, &mut cursor, &mut drafts)
                .instrument(span)
                .await?;
            match &r {
                ServerMsg::Ack { .. } => accepted += 1,
                _ => rejected += 1,
            }
            replies.push(r);
        }
        let cur = tracing::Span::current();
        cur.record("from_sync_id", last);
        cur.record("to_sync_id", cursor);
        st.commit().await?;
        if !drafts.is_empty() {
            let pkt = Packet {
                from_sync_id: last,
                to_sync_id: cursor,
                actions: drafts,
            };
            match self.codec.encode(&pkt) {
                Ok(bytes) => {
                    if let Err(e) = self.bus.publish(&Self::subject(ws), bytes).await {
                        tracing::warn!(error = %e, "bus publish failed; clients will repair the gap");
                    }
                }
                Err(e) => tracing::error!(error = %e, "encode packet"),
            }
        }
        metrics::counter!("tracklet_mutations_total").increment(accepted);
        metrics::counter!("tracklet_mutations_rejected_total").increment(rejected);
        for job in jobs {
            metrics::histogram!("tracklet_mutation_seconds")
                .record(job.started.elapsed().as_secs_f64());
        }
        Ok(replies)
    }

    /// Apply one client transaction inside the open storage transaction. Its writes live in a
    /// savepoint: a rejection rolls back only itself and records the rejection result.
    async fn apply_one(
        &self,
        st: &mut dyn StoreTx,
        ws: Uuid,
        job: &Job,
        cursor: &mut i64,
        drafts: &mut Vec<SyncAction>,
    ) -> Result<ServerMsg, StoreError> {
        let (ctx, tx) = (&job.ctx, &job.tx);
        if let Some(prev) = st.tx_result(tx.tx_id).await? {
            return Ok(reply(tx.tx_id, &prev));
        }
        let ms = st
            .find(ModelKind::Membership, "user_id", ctx.user_id)
            .await?;
        let principal = principal_from(ctx, &ms);
        let ts = self.clock.now_ms();
        let mut changed = false;
        for expect in &job.expect {
            let now = st.get(expect.model, expect.id).await?;
            changed |= now.map(|row| row.fields) != expect.fields;
        }
        if changed {
            let r = StoredTx {
                ok: false,
                sync_id: *cursor,
                error: Some(CHANGED_SINCE.into()),
            };
            st.record_tx(tx.tx_id, r.clone()).await?;
            return Ok(reply(tx.tx_id, &r));
        }
        // Someone's write that changes or removes an owner's own membership must leave the
        // workspace an owner (TRK-196). The server's own writes (deleting a workspace) are free.
        let mut owner_at_stake = false;
        if !principal.system {
            for op in &tx.ops {
                let (model, id) = op.target();
                if model == ModelKind::Membership && !matches!(op, Op::Insert { .. }) {
                    let row = st.get(model, id).await?;
                    owner_at_stake |= row.as_ref().is_some_and(integrity::workspace_owner);
                }
            }
        }
        st.savepoint().await?;
        let (outcome, mut mine) = {
            let mut w = Work {
                tx: &mut *st,
                ws,
                p: &principal,
                by_key: ctx.token.is_some() && !principal.system,
                ts,
                tx_id: tx.tx_id,
                drafts: vec![],
                derived: 0,
                touched: BTreeMap::new(),
                moves: moves::Moves::of(&tx.ops),
            };
            let mut outcome: Result<(), Reject> = Ok(());
            for op in &tx.ops {
                if let Err(e) = w.apply(op).await {
                    outcome = Err(e);
                    break;
                }
            }
            if outcome.is_ok() {
                outcome = w.finish_moves().await;
            }
            if outcome.is_ok() {
                outcome = w.finish_covering().await;
            }
            if outcome.is_ok() && owner_at_stake {
                outcome = w.keep_an_owner().await;
            }
            (outcome, std::mem::take(&mut w.drafts))
        };
        match outcome {
            Err(Reject::Store(e)) => Err(e),
            Err(Reject::Msg(m)) => {
                st.rollback_savepoint().await?;
                let r = StoredTx {
                    ok: false,
                    sync_id: *cursor,
                    error: Some(m),
                };
                st.record_tx(tx.tx_id, r.clone()).await?;
                Ok(reply(tx.tx_id, &r))
            }
            Ok(()) => {
                for (i, a) in mine.iter_mut().enumerate() {
                    a.sync_id = *cursor + 1 + i as i64;
                }
                let to = *cursor + mine.len() as i64;
                tracing::Span::current().record("sync_id", to);
                let r = StoredTx {
                    ok: true,
                    sync_id: to,
                    error: None,
                };
                st.append(mine.clone()).await?;
                st.release_savepoint().await?;
                st.record_tx(tx.tx_id, r.clone()).await?;
                *cursor = to;
                drafts.extend(mine);
                Ok(reply(tx.tx_id, &r))
            }
        }
    }
}
