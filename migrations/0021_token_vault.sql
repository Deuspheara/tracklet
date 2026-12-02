-- The token vault (ADR 0031): one sealed pair of tokens per connection that keeps any, never in
-- the clear. AES-256-GCM under the key version named; `generation` changes at every write so
-- that only one refresh of a rotating token wins. Backups dump this table without its rows.
CREATE TABLE connector_tokens (
    connection_id uuid        PRIMARY KEY REFERENCES connections ON DELETE CASCADE,
    key_version   integer     NOT NULL,
    nonce         bytea       NOT NULL,
    sealed        bytea       NOT NULL,
    generation    bigint      NOT NULL DEFAULT 1,
    -- When the access token ends, to refresh it without opening it.
    expires_at    timestamptz,
    refreshed_at  timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now()
);

-- A connect flow's PKCE verifier, deleted with the flow.
ALTER TABLE connect_states ADD COLUMN verifier text;

-- Imports started from the web (ADR 0031): who, what, how it went. Never a credential.
CREATE TABLE import_runs (
    id           uuid        PRIMARY KEY,
    workspace_id uuid        NOT NULL,
    started_by   uuid        NOT NULL,
    -- `jira` (its API) or `jira_csv` (its export file).
    source       text        NOT NULL,
    project      text        NOT NULL,
    -- `running`, `done` or `failed`.
    state        text        NOT NULL DEFAULT 'running',
    issues       integer     NOT NULL DEFAULT 0,
    report       text[]      NOT NULL DEFAULT '{}',
    created_at   timestamptz NOT NULL DEFAULT now(),
    finished_at  timestamptz
);
CREATE INDEX import_runs_workspace_idx ON import_runs (workspace_id, created_at DESC);
-- One run at a time per workspace, whichever replica started it.
CREATE UNIQUE INDEX import_runs_one_running ON import_runs (workspace_id) WHERE state = 'running';
