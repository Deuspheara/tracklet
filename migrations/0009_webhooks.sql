-- Webhooks the server calls when issues, comments or projects change. As with GitHub, the
-- signing secret is not stored: it is derived from SECRET_KEY and `secret_salt`.
CREATE TABLE webhooks (
    id           uuid    PRIMARY KEY,
    workspace_id uuid    NOT NULL,
    url          text    NOT NULL,
    events       text[]  NOT NULL,
    enabled      boolean NOT NULL DEFAULT true,
    secret_salt  bytea   NOT NULL,
    -- Whose eyes: only what this person may read is sent, while they administer the workspace.
    created_by   uuid    NOT NULL,
    created_at   bigint  NOT NULL,
    -- The position in the change log up to which events have been queued.
    cursor       bigint  NOT NULL
);
CREATE INDEX webhooks_workspace_idx ON webhooks (workspace_id);

CREATE TABLE webhook_deliveries (
    id           uuid   PRIMARY KEY,
    webhook_id   uuid   NOT NULL REFERENCES webhooks ON DELETE CASCADE,
    -- The change it reports (NULL for a test delivery).
    sync_id      bigint,
    event        text   NOT NULL,
    body         text   NOT NULL,
    created_at   bigint NOT NULL,
    attempts     int    NOT NULL DEFAULT 0,
    -- When to try next; NULL once delivered or given up.
    next_at      bigint,
    delivered_at bigint,
    -- What the latest attempt got: an HTTP status, or why there was none.
    outcome      text,
    UNIQUE (webhook_id, sync_id)
);
CREATE INDEX webhook_deliveries_due_idx ON webhook_deliveries (next_at) WHERE next_at IS NOT NULL;
CREATE INDEX webhook_deliveries_latest_idx ON webhook_deliveries (webhook_id, created_at);
