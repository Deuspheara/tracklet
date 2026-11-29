-- GitHub integration: one webhook per workspace, which teams it may touch, and the deliveries
-- already handled. The webhook secret is not stored: it is derived from the server's SECRET_KEY
-- and `secret_salt`, so a database dump cannot sign a delivery.
CREATE TABLE github_integrations (
    workspace_id     uuid PRIMARY KEY,
    hook_id          uuid NOT NULL UNIQUE,
    secret_salt      bytea NOT NULL,
    created_by       uuid NOT NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    rotated_at       timestamptz,
    last_delivery_at timestamptz,
    last_delivery    text,
    -- The latest delivery refused because its signature did not match.
    rejected_at      timestamptz
);

-- A team without a row here is never touched. A NULL status means "do not move".
CREATE TABLE github_team_rules (
    workspace_id uuid    NOT NULL REFERENCES github_integrations ON DELETE CASCADE,
    team_id      uuid    NOT NULL,
    enabled      boolean NOT NULL,
    on_start     uuid,
    on_review    uuid,
    on_merge     uuid,
    PRIMARY KEY (workspace_id, team_id)
);

-- Hashes of signed bodies already applied: a replayed delivery does nothing.
CREATE TABLE github_deliveries (
    workspace_id uuid  NOT NULL REFERENCES github_integrations ON DELETE CASCADE,
    body_hash    bytea NOT NULL,
    received_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, body_hash)
);
CREATE INDEX github_deliveries_age_idx ON github_deliveries (received_at);
