//! Handing work to Temporal. Whatever causes a signal writes it here in its own transaction;
//! the dispatcher (one replica, `jobs`) sends each with signal-with-start and removes it. With
//! Temporal down the rows wait, and are sent with growing pauses.
//!
//! Owns: `Temporal`, `enqueue`, `enqueue_sync`, `dispatch`, `restart_syncs`. Table:
//! `workflow_outbox`.
//! Not allowed: a signal that carries data: workflows read what is waiting from the database.
use super::contract::sync;
use crate::config::TemporalConfig;
use crate::state::AppState;
use sqlx::PgConnection;
use std::time::Duration;
use temporalio_client::{
    Client, ClientOptions, Connection, ConnectionOptions, UntypedSignal, UntypedWorkflow,
    WorkflowStartOptions, WorkflowTerminateOptions,
};
use temporalio_common::data_converters::{PayloadConverter, RawValue};
use tokio::sync::OnceCell;
use uuid::Uuid;

/// Rows looked at in one pass.
const PAGE: i64 = 500;
/// Left between two signals: no more than 100 workflows are started or woken a second.
const PACE: Duration = Duration::from_millis(10);
/// A call to Temporal that takes longer is given up and tried again.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The way to Temporal, connected when first used.
pub struct Temporal {
    config: TemporalConfig,
    client: OnceCell<Client>,
}

impl Temporal {
    pub fn new(config: &TemporalConfig) -> Self {
        Self {
            config: config.clone(),
            client: OnceCell::new(),
        }
    }

    /// The queue our worker serves.
    pub fn task_queue(&self) -> &str {
        &self.config.task_queue
    }

    pub async fn client(&self) -> anyhow::Result<Client> {
        let client = self
            .client
            .get_or_try_init(|| async { connect(&self.config).await })
            .await?;
        Ok(client.clone())
    }
}

/// A client of the Temporal at `config`.
pub async fn connect(config: &TemporalConfig) -> anyhow::Result<Client> {
    let address = if config.address.contains("://") {
        config.address.clone()
    } else {
        format!("http://{}", config.address)
    };
    let options = ConnectionOptions::new(address.parse::<url::Url>()?)
        .identity("tracklet".to_owned())
        .build();
    let connection = tokio::time::timeout(TIMEOUT, Connection::connect(options)).await??;
    let namespace = ClientOptions::new(config.namespace.clone()).build();
    Ok(Client::new(connection, namespace)?)
}

/// Have workflow `workflow_id` told `signal`, starting a `workflow` with `input` if it is not
/// running. In the caller's transaction, so that the signal exists exactly when what caused it
/// does.
pub async fn enqueue(
    tx: &mut PgConnection,
    workflow: &str,
    workflow_id: &str,
    signal: &str,
    input: &impl serde::Serialize,
) -> sqlx::Result<()> {
    let input = serde_json::to_value(input).unwrap_or_default();
    sqlx::query!(
        "INSERT INTO workflow_outbox (workflow, workflow_id, signal, input)
         VALUES ($1, $2, $3, $4)",
        workflow,
        workflow_id,
        signal,
        input
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// [`enqueue`] for the sync workflow of `connection`.
pub async fn enqueue_sync(
    tx: &mut PgConnection,
    connection: Uuid,
    signal: &str,
) -> sqlx::Result<()> {
    let input = sync::Input {
        connection,
        next_at_ms: None,
        revoked: false,
    };
    enqueue(tx, sync::WORKFLOW, &sync::id(connection), signal, &input).await
}

/// Send what is due, oldest first; deliveries gathered since the last pass become one signal.
/// Answers how many signals were sent. A failure stops the pass: Temporal is likely away.
pub async fn dispatch(st: &AppState) -> anyhow::Result<usize> {
    let Some(temporal) = &st.integrations.temporal else {
        return Ok(0);
    };
    let rows = sqlx::query!(
        "SELECT id, workflow, workflow_id, signal, input, attempts FROM workflow_outbox
         WHERE next_at <= now() ORDER BY id LIMIT $1",
        PAGE
    )
    .fetch_all(&st.pg)
    .await?;
    // One signal per workflow and kind, in the order the first of each was written.
    let mut groups: Vec<(usize, Vec<i64>)> = vec![];
    for (at, row) in rows.iter().enumerate() {
        let same = groups.iter_mut().find(|(first, _)| {
            let first = &rows[*first];
            first.workflow_id == row.workflow_id && first.signal == row.signal
        });
        match same {
            Some((_, ids)) => ids.push(row.id),
            None => groups.push((at, vec![row.id])),
        }
    }
    let mut sent = 0;
    for (first, ids) in groups {
        let row = &rows[first];
        let outcome = async {
            let client = temporal.client().await?;
            let start = WorkflowStartOptions::new(temporal.task_queue(), &row.workflow_id).build();
            signal(&client, &row.workflow, &row.signal, &row.input, start).await
        }
        .await;
        match outcome {
            Ok(()) => {
                sqlx::query!("DELETE FROM workflow_outbox WHERE id = ANY($1)", &ids)
                    .execute(&st.pg)
                    .await?;
                sent += 1;
                tokio::time::sleep(PACE).await;
            }
            Err(e) => {
                // 2 s, 4 s, 8 s, … up to five minutes.
                let pause = 2_i64
                    .saturating_pow(row.attempts.clamp(0, 8) as u32 + 1)
                    .min(300);
                sqlx::query!(
                    "UPDATE workflow_outbox SET attempts = attempts + 1, problem = $2,
                         next_at = now() + make_interval(secs => $3)
                     WHERE id = ANY($1)",
                    &ids,
                    e.to_string(),
                    pause as f64
                )
                .execute(&st.pg)
                .await?;
                return Err(e);
            }
        }
    }
    Ok(sent)
}

/// End every connection's workflow and queue its start: after a restore the database is the
/// truth, whatever Temporal remembers. Answers how many connections there are.
pub async fn restart_syncs(st: &AppState) -> anyhow::Result<usize> {
    let temporal = st
        .integrations
        .temporal
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("set TEMPORAL_ADDRESS"))?;
    let client = temporal.client().await?;
    let connections = sqlx::query_scalar!("SELECT id FROM connections")
        .fetch_all(&st.pg)
        .await?;
    for &id in &connections {
        let handle = client.get_workflow_handle::<UntypedWorkflow>(sync::id(id));
        let reason = WorkflowTerminateOptions::builder()
            .reason("restart after a restore".to_string())
            .build();
        // One that is not running needs no ending.
        if let Err(e) = tokio::time::timeout(TIMEOUT, handle.terminate(reason)).await? {
            tracing::info!(connection = %id, error = %e, "no workflow to end");
        }
        let mut tx = st.pg.begin().await?;
        enqueue_sync(&mut tx, id, sync::SYNC_NOW).await?;
        tx.commit().await?;
        tokio::time::sleep(PACE).await;
    }
    Ok(connections.len())
}

async fn signal(
    client: &Client,
    workflow: &str,
    signal: &str,
    input: &serde_json::Value,
    start: WorkflowStartOptions,
) -> anyhow::Result<()> {
    let converter = PayloadConverter::serde_json();
    let started = client.signal_with_start_workflow(
        UntypedWorkflow::new(workflow),
        RawValue::from_value(input, &converter),
        UntypedSignal::<UntypedWorkflow>::new(signal),
        // The signals take nothing: that is written as a null, not as an empty payload.
        RawValue::from_value(&(), &converter),
        start,
    );
    tokio::time::timeout(TIMEOUT, started).await??;
    Ok(())
}
