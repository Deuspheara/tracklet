-- Sync core: per-workspace ordering, generic entity table, action log, idempotency.

CREATE TABLE workspace_sync_state (
    workspace_id         uuid PRIMARY KEY,
    last_sync_id         bigint NOT NULL DEFAULT 0,
    min_retained_sync_id bigint NOT NULL DEFAULT 0
);

-- One row per entity. `fields` is MessagePack (see ADR 0004/0006); `groups` are its sync groups.
CREATE TABLE entities (
    workspace_id uuid   NOT NULL,
    model        text   NOT NULL,
    id           uuid   NOT NULL,
    fields       bytea  NOT NULL,
    groups       uuid[] NOT NULL,
    PRIMARY KEY (workspace_id, model, id)
);
CREATE INDEX entities_groups_idx ON entities USING gin (groups);

-- Secondary index for reference fields (the server-side twin of the client pool indexes).
CREATE TABLE entity_refs (
    workspace_id uuid NOT NULL,
    model        text NOT NULL,
    field        text NOT NULL,
    value        uuid NOT NULL,
    id           uuid NOT NULL,
    PRIMARY KEY (workspace_id, model, field, value, id)
);
CREATE INDEX entity_refs_owner_idx ON entity_refs (workspace_id, model, id);

-- The sync-action log. Partitioned by workspace hash; (workspace_id, sync_id) is the cursor.
CREATE TABLE sync_actions (
    workspace_id uuid     NOT NULL,
    sync_id      bigint   NOT NULL,
    model        text     NOT NULL,
    model_id     uuid     NOT NULL,
    action       smallint NOT NULL,
    data         bytea    NOT NULL,
    sync_groups  uuid[]   NOT NULL,
    row_groups   uuid[]   NOT NULL DEFAULT '{}',
    tx_id        uuid     NOT NULL,
    actor_id     uuid     NOT NULL,
    created_at   bigint   NOT NULL,
    PRIMARY KEY (workspace_id, sync_id)
) PARTITION BY HASH (workspace_id);
CREATE TABLE sync_actions_p0 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 0);
CREATE TABLE sync_actions_p1 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 1);
CREATE TABLE sync_actions_p2 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 2);
CREATE TABLE sync_actions_p3 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 3);
CREATE TABLE sync_actions_p4 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 4);
CREATE TABLE sync_actions_p5 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 5);
CREATE TABLE sync_actions_p6 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 6);
CREATE TABLE sync_actions_p7 PARTITION OF sync_actions FOR VALUES WITH (MODULUS 8, REMAINDER 7);

-- Idempotency: tx_id -> stored result (accepts and rejections).
CREATE TABLE applied_txs (
    workspace_id uuid    NOT NULL,
    tx_id        uuid    NOT NULL,
    ok           boolean NOT NULL,
    sync_id      bigint  NOT NULL,
    error        text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, tx_id)
);

-- Monotonic counters (issue numbers per team, cycle numbers).
CREATE TABLE counters (
    workspace_id uuid   NOT NULL,
    key          uuid   NOT NULL,
    value        bigint NOT NULL,
    PRIMARY KEY (workspace_id, key)
);
