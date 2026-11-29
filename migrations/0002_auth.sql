-- Accounts span workspaces; the per-workspace `user` entity reuses the account id.
CREATE TABLE accounts (
    id         uuid PRIMARY KEY,
    email      text NOT NULL UNIQUE,
    name       text NOT NULL,
    kind       smallint NOT NULL DEFAULT 0, -- 0 human, 1 agent
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE magic_links (
    token_hash bytea PRIMARY KEY,
    email      text NOT NULL,
    expires_at timestamptz NOT NULL,
    used_at    timestamptz
);

-- Opaque session tokens and personal/agent API tokens. Only hashes are stored.
CREATE TABLE api_tokens (
    token_hash   bytea PRIMARY KEY,
    account_id   uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    workspace_id uuid,            -- NULL = usable in any workspace the account belongs to
    kind         text NOT NULL,   -- session | personal | agent
    scopes       text NOT NULL,   -- space separated: read write comment
    name         text NOT NULL DEFAULT '',
    expires_at   timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz
);
CREATE INDEX api_tokens_account_idx ON api_tokens (account_id);

CREATE TABLE workspaces_index (
    workspace_id uuid PRIMARY KEY,
    slug         text NOT NULL UNIQUE,
    name         text NOT NULL
);
CREATE TABLE workspace_members (
    workspace_id uuid NOT NULL,
    account_id   uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    PRIMARY KEY (workspace_id, account_id)
);
CREATE TABLE invitations (
    token_hash   bytea PRIMARY KEY,
    workspace_id uuid NOT NULL,
    email        text NOT NULL,
    role         smallint NOT NULL,
    team_id      uuid,
    expires_at   timestamptz NOT NULL,
    accepted_at  timestamptz
);

-- Snapshots written to object storage for bootstrap.
CREATE TABLE snapshots (
    workspace_id uuid   NOT NULL,
    group_id     uuid   NOT NULL,
    sync_id      bigint NOT NULL,
    object_key   text   NOT NULL,
    rows         bigint NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, group_id, sync_id)
);
