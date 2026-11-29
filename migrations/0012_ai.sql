-- What agents did: every call, every approval, every run and what was said in it. The calls and
-- approvals are the audit log and are not rewritten; the messages of runs are deleted after the
-- retention period.

CREATE TABLE ai_settings (
    workspace_id   uuid        PRIMARY KEY,
    enabled        boolean     NOT NULL DEFAULT true,
    -- Every write needs a person, however small.
    confirm_writes boolean     NOT NULL DEFAULT false,
    updated_by     uuid        NOT NULL,
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE ai_runs (
    id            uuid        PRIMARY KEY,
    workspace_id  uuid        NOT NULL,
    created_by    uuid        NOT NULL,
    prompt        text        NOT NULL,
    -- The model asked for; the one that answered is on each message.
    model         text        NOT NULL,
    status        text        NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'waiting', 'done', 'failed', 'cancelled')),
    summary       text,
    problem       text,
    turns         integer     NOT NULL DEFAULT 0,
    input_tokens  bigint      NOT NULL DEFAULT 0,
    output_tokens bigint      NOT NULL DEFAULT 0,
    created_at    timestamptz NOT NULL DEFAULT now(),
    finished_at   timestamptz
);
CREATE INDEX ai_runs_workspace_idx ON ai_runs (workspace_id, created_at DESC);

CREATE TABLE ai_messages (
    run_id      uuid        NOT NULL REFERENCES ai_runs ON DELETE CASCADE,
    seq         integer     NOT NULL,
    role        text        NOT NULL CHECK (role IN ('user', 'assistant')),
    -- The content blocks exactly as sent or received: replayed unchanged.
    content     jsonb       NOT NULL,
    model       text,
    stop_reason text,
    usage       jsonb,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (run_id, seq)
);

CREATE TABLE ai_tool_calls (
    id           uuid        PRIMARY KEY,
    workspace_id uuid        NOT NULL,
    run_id       uuid        REFERENCES ai_runs ON DELETE SET NULL,
    -- The API key a call over MCP came with.
    token_id     uuid,
    on_behalf_of uuid        NOT NULL,
    -- What the caller was allowed, as granted when the call arrived.
    may_read     boolean     NOT NULL,
    may_write    boolean     NOT NULL,
    tool         text        NOT NULL,
    input        jsonb       NOT NULL,
    input_hash   text        NOT NULL,
    -- The model's own name for the call.
    model_ref    text,
    preview      jsonb,
    status       text        NOT NULL DEFAULT 'proposed' CHECK (status IN
        ('proposed', 'waiting', 'allowed', 'done', 'refused', 'rejected', 'expired', 'failed',
         'undone')),
    result       jsonb,
    undo         jsonb,
    problem      text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    finished_at  timestamptz,
    undone_at    timestamptz,
    undone_by    uuid
);
CREATE INDEX ai_tool_calls_workspace_idx ON ai_tool_calls (workspace_id, created_at DESC);
CREATE INDEX ai_tool_calls_run_idx ON ai_tool_calls (run_id);

CREATE TABLE ai_approvals (
    id            uuid        PRIMARY KEY,
    call_id       uuid        NOT NULL REFERENCES ai_tool_calls ON DELETE CASCADE,
    workspace_id  uuid        NOT NULL,
    requested_for uuid        NOT NULL,
    why           text        NOT NULL,
    preview       jsonb       NOT NULL,
    status        text        NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected', 'expired', 'void')),
    expires_at    timestamptz NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    decided_by    uuid,
    decided_at    timestamptz,
    -- Set when the approval also granted a batch.
    batch_rows    integer
);
CREATE INDEX ai_approvals_pending_idx ON ai_approvals (workspace_id) WHERE status = 'pending';
CREATE UNIQUE INDEX ai_approvals_one_pending ON ai_approvals (call_id) WHERE status = 'pending';

-- Up to this many more rows of one tool in one run.
CREATE TABLE ai_grants (
    approval_id  uuid        PRIMARY KEY REFERENCES ai_approvals ON DELETE CASCADE,
    workspace_id uuid        NOT NULL,
    run_id       uuid        NOT NULL REFERENCES ai_runs ON DELETE CASCADE,
    tool         text        NOT NULL,
    rows_left    integer     NOT NULL,
    expires_at   timestamptz NOT NULL
);

-- Rows written or approved, counted against the limits.
CREATE TABLE ai_writes (
    call_id      uuid        PRIMARY KEY REFERENCES ai_tool_calls ON DELETE CASCADE,
    workspace_id uuid        NOT NULL,
    user_id      uuid        NOT NULL,
    run_id       uuid,
    token_id     uuid,
    rows         integer     NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ai_writes_window_idx ON ai_writes (workspace_id, user_id, created_at);

-- One row to lock per person and workspace, so that parallel calls are counted one by one.
CREATE TABLE ai_gate_locks (
    workspace_id uuid NOT NULL,
    user_id      uuid NOT NULL,
    PRIMARY KEY (workspace_id, user_id)
);
