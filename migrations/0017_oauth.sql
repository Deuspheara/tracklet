-- Tracklet as an OAuth 2.1 provider, REST hook subscriptions and who made a change (ADR 0027).
-- Server-only tables: nothing here is synced.

-- Apps that may ask for a grant.
CREATE TABLE oauth_clients (
    client_id      text        PRIMARY KEY,
    -- ours (registered by the operator), metadata (a Client ID Metadata Document) or dynamic.
    registration   text        NOT NULL,
    name           text        NOT NULL,
    redirect_uris  text[]      NOT NULL,
    -- automation or assistant: what its grants are.
    grant_kind     text        NOT NULL,
    -- SHA-256 of the secret of a confidential client (ours only).
    secret_hash    bytea,
    -- A metadata document's address host, or a logo address it gave.
    logo_uri       text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    -- When a metadata document was last fetched (or failed: `failed` set).
    fetched_at     timestamptz,
    failed         boolean     NOT NULL DEFAULT false
);

-- One app's permission to act for one person in one workspace.
CREATE TABLE oauth_grants (
    id           uuid        PRIMARY KEY,
    client_id    text        NOT NULL REFERENCES oauth_clients (client_id) ON DELETE CASCADE,
    account_id   uuid        NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    workspace_id uuid        NOT NULL,
    kind         text        NOT NULL,
    scopes       text        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    UNIQUE (client_id, account_id, workspace_id)
);
CREATE INDEX oauth_grants_account_idx ON oauth_grants (account_id);

-- An authorization waiting for the person's answer; used once.
CREATE TABLE oauth_requests (
    id             bytea       PRIMARY KEY,
    client_id      text        NOT NULL REFERENCES oauth_clients (client_id) ON DELETE CASCADE,
    redirect_uri   text        NOT NULL,
    code_challenge text        NOT NULL,
    scopes         text        NOT NULL,
    state          text,
    resource       text,
    expires_at     timestamptz NOT NULL,
    used_at        timestamptz
);

-- A code handed to the app; used once.
CREATE TABLE oauth_codes (
    code_hash      bytea       PRIMARY KEY,
    grant_id       uuid        NOT NULL REFERENCES oauth_grants (id) ON DELETE CASCADE,
    client_id      text        NOT NULL,
    redirect_uri   text        NOT NULL,
    code_challenge text        NOT NULL,
    -- The family of tokens it started, ended if the code is used again.
    family_id      uuid        NOT NULL,
    expires_at     timestamptz NOT NULL,
    used_at        timestamptz
);

-- Refresh tokens: each refresh replaces one with the next of the same family.
CREATE TABLE oauth_refresh (
    token_hash  bytea       PRIMARY KEY,
    grant_id    uuid        NOT NULL REFERENCES oauth_grants (id) ON DELETE CASCADE,
    family_id   uuid        NOT NULL,
    -- The token this one replaced.
    parent_hash bytea,
    created_at  timestamptz NOT NULL DEFAULT now(),
    used_at     timestamptz,
    expires_at  timestamptz NOT NULL
);
CREATE INDEX oauth_refresh_family_idx ON oauth_refresh (family_id);
CREATE INDEX oauth_refresh_parent_idx ON oauth_refresh (parent_hash) WHERE parent_hash IS NOT NULL;

-- Access tokens are api_tokens of kind 'oauth'; the gate's run tokens may carry a grant too.
ALTER TABLE api_tokens ADD COLUMN grant_id uuid REFERENCES oauth_grants (id) ON DELETE CASCADE;
ALTER TABLE api_tokens ADD COLUMN family_id uuid;
-- The key a gate run token acts for (its writes are that key's).
ALTER TABLE api_tokens ADD COLUMN origin_token uuid;
CREATE INDEX api_tokens_grant_idx ON api_tokens (grant_id) WHERE grant_id IS NOT NULL;
CREATE INDEX api_tokens_family_idx ON api_tokens (family_id) WHERE family_id IS NOT NULL;

-- Which grant or key sent a transaction of the public API (loop prevention, activity).
CREATE TABLE change_origins (
    workspace_id uuid        NOT NULL,
    tx_id        uuid        NOT NULL,
    grant_id     uuid,
    token_id     uuid,
    -- The change's last position in the log, once it is committed.
    sync_id      bigint,
    at           timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, tx_id)
);
CREATE INDEX change_origins_grant_idx ON change_origins (grant_id, at) WHERE grant_id IS NOT NULL;
CREATE INDEX change_origins_at_idx ON change_origins (at);

-- Webhooks: an admin's (the settings page) or a subscription of a grant or key.
ALTER TABLE webhooks ADD COLUMN kind text NOT NULL DEFAULT 'admin';
ALTER TABLE webhooks ADD COLUMN grant_id uuid REFERENCES oauth_grants (id) ON DELETE CASCADE;
ALTER TABLE webhooks ADD COLUMN token_id uuid REFERENCES api_tokens (id) ON DELETE CASCADE;
-- Only the issues of this team, when set.
ALTER TABLE webhooks ADD COLUMN team_id uuid;
CREATE INDEX webhooks_grant_idx ON webhooks (grant_id) WHERE grant_id IS NOT NULL;
CREATE INDEX webhooks_token_idx ON webhooks (token_id) WHERE token_id IS NOT NULL;

-- The connected app a gated call was made by: its run key acts for that grant.
ALTER TABLE ai_tool_calls ADD COLUMN grant_id uuid;
