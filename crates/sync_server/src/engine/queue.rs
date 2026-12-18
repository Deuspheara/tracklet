//! Group commit: transactions queue per workspace and one leader drains them.
//!
//! Owns: `submit`, `mutate`, `mutate_expecting`, `lead`.
//! Must not: apply anything itself: `pipeline` does.
use super::*;

impl Engine {
    /// Queue a transaction for group commit and return a handle to await its result.
    ///
    /// Enqueueing happens here, synchronously, so transactions submitted in order are applied
    /// in order (a session can pipeline without awaiting each reply). Per workspace, one leader
    /// drains up to [`MAX_BATCH`] queued transactions and applies them in a single storage
    /// transaction (one savepoint each); an idle queue is served immediately, with no delay.
    pub fn submit(&self, ctx: &AuthCtx, tx: Transaction) -> Pending {
        self.queue(ctx, tx, vec![], Box::new(()))
    }

    /// [`Engine::submit`], keeping `held` for as long as the transaction is in memory here,
    /// whether or not anyone still waits for its result.
    pub fn submit_held(&self, ctx: &AuthCtx, tx: Transaction, held: Held) -> Pending {
        self.queue(ctx, tx, vec![], held)
    }

    pub(super) fn queue(
        &self,
        ctx: &AuthCtx,
        tx: Transaction,
        expect: Vec<Expect>,
        held: Held,
    ) -> Pending {
        if tx.ops.len() > MAX_OPS_PER_TX {
            return Pending::Ready(Some(Err(EngineError::BadRequest(
                "too many operations".into(),
            ))));
        }
        let ws = ctx.workspace_id;
        let (reply, rx) = tokio::sync::oneshot::channel();
        let job = Job {
            _held: held,
            ctx: ctx.clone(),
            tx,
            expect,
            started: std::time::Instant::now(),
            reply,
        };
        let lead = {
            let mut q = self.queues.lock();
            let q = q.entry(ws).or_default();
            q.jobs.push_back(job);
            !std::mem::replace(&mut q.running, true)
        };
        let mut inline = None;
        if lead {
            match tokio::runtime::Handle::try_current() {
                Ok(h) => {
                    h.spawn(self.clone().lead(ws));
                }
                // No runtime (the deterministic simulation): the awaiting caller leads.
                Err(_) => inline = Some((self.clone(), ws)),
            }
        }
        Pending::Queued { rx, inline }
    }

    pub async fn mutate(&self, ctx: &AuthCtx, tx: Transaction) -> Result<ServerMsg, EngineError> {
        self.submit(ctx, tx).wait().await
    }

    /// [`Engine::mutate`], refused with [`CHANGED_SINCE`] unless every row in `expect` is
    /// still as it was read: checked in the transaction that writes, so nothing can change in
    /// between. Repeating an applied `tx_id` answers as before, whatever the rows are now.
    pub async fn mutate_expecting(
        &self,
        ctx: &AuthCtx,
        tx: Transaction,
        expect: Vec<Expect>,
    ) -> Result<ServerMsg, EngineError> {
        self.queue(ctx, tx, expect, Box::new(())).wait().await
    }

    /// Leader loop for one workspace: drain the queue in batches until it is empty.
    pub(super) async fn lead(self, ws: Uuid) {
        loop {
            let batch: Vec<Job> = {
                let mut qs = self.queues.lock();
                let Some(q) = qs.get_mut(&ws) else { return };
                let n = q.jobs.len().min(self.max_batch.max(1));
                if n == 0 {
                    qs.remove(&ws);
                    return;
                }
                q.jobs.drain(..n).collect()
            };
            self.run_batch(ws, batch).await;
        }
    }
}
