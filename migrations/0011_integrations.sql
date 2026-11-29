-- Connections to outside products, what their webhooks said, and the work handed to Temporal.
-- Nothing here is a secret: a provider's tokens are never stored.

CREATE TABLE connections (
    id             uuid PRIMARY KEY,
    workspace_id   uuid        NOT NULL,
    provider       text        NOT NULL,
    -- The provider's name for it: a GitHub App installation.
    external_id    text        NOT NULL,
    account        text        NOT NULL,
    created_by     uuid        NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    -- The provider withdrew or suspended it: someone must connect again.
    revoked_at     timestamptz,
    -- What decides how often it is reconciled.
    signed_at      timestamptz,          -- the last correctly signed delivery
    unannounced_at timestamptz,          -- the last change found that no delivery had announced
    degraded_at    timestamptz,          -- the last time runs failed three times in a row
    changed_at     timestamptz,          -- the last data change
    synced_at      timestamptz,          -- the last successful run
    next_sync_at   timestamptz,
    failures       integer     NOT NULL DEFAULT 0,
    problem        text,
    -- One account of a provider belongs to one workspace.
    UNIQUE (provider, external_id)
);
CREATE INDEX connections_workspace_idx ON connections (workspace_id);

-- How far each stream of a connection (a repository) has been read.
CREATE TABLE connection_streams (
    connection_id uuid NOT NULL REFERENCES connections ON DELETE CASCADE,
    stream        text NOT NULL,
    since         text,
    tag           text,
    PRIMARY KEY (connection_id, stream)
);

-- A connect flow under way: the hash of the value that must come back, once.
CREATE TABLE connect_states (
    state_hash   bytea       PRIMARY KEY,
    workspace_id uuid        NOT NULL,
    account_id   uuid        NOT NULL,
    provider     text        NOT NULL,
    expires_at   timestamptz NOT NULL
);

-- Signed deliveries, stored before they are answered and applied later, once.
CREATE TABLE connector_events (
    id            bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    body_hash     bytea       NOT NULL,
    kind          text        NOT NULL,
    -- Dropped once applied; the hash stays to refuse a replay.
    body          bytea,
    received_at   timestamptz NOT NULL DEFAULT now(),
    applied_at    timestamptz,
    UNIQUE (connection_id, body_hash)
);
CREATE INDEX connector_events_waiting_idx ON connector_events (connection_id, id)
    WHERE applied_at IS NULL;

-- Signals to send to Temporal, written in the transaction of what caused them.
CREATE TABLE workflow_outbox (
    id          bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workflow    text        NOT NULL,
    workflow_id text        NOT NULL,
    signal      text        NOT NULL,
    -- The workflow's input, should it have to be started.
    input       jsonb       NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    next_at     timestamptz NOT NULL DEFAULT now(),
    attempts    integer     NOT NULL DEFAULT 0,
    problem     text
);

-- Items that could not be applied: kept to be looked at; the cursor moves past them.
CREATE TABLE sync_dead_letters (
    id            bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    what          text        NOT NULL,
    problem       text        NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now()
);

-- Writes at a provider, one row per intended write: reserved before the call, completed after.
CREATE TABLE external_effects (
    key           text        PRIMARY KEY,
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    reserved_at   timestamptz NOT NULL DEFAULT now(),
    receipt       jsonb,
    completed_at  timestamptz
);

-- Which teams GitHub may touch now applies to the app's connections as well as to the webhook.
ALTER TABLE github_team_rules DROP CONSTRAINT github_team_rules_workspace_id_fkey;

-- Links a person asked for: an edited pull request title does not remove them.
CREATE TABLE pinned_git_links (
    workspace_id uuid        NOT NULL,
    link_id      uuid        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, link_id)
);

-- When each background service was last seen, and when the operator was last told of a problem.
CREATE TABLE service_heartbeats (
    name    text        PRIMARY KEY,
    seen_at timestamptz NOT NULL
);
CREATE TABLE operator_alerts (
    kind     text        PRIMARY KEY,
    -- The last time it was seen, for problems that only happen at a moment.
    noted_at timestamptz,
    sent_at  timestamptz
);
