-- Which agent, key or app made a change the journal shows (TRK-442). Unlike change_origins, it
-- is kept as long as the row. No row: the person made it in their own session, or it is older.
-- Server-only: never synced to apps.
CREATE TABLE change_authors (
    workspace_id uuid NOT NULL,
    row_id       uuid NOT NULL,
    -- The agent's call (`ai_tool_calls`), when it went through the gate.
    call_id      uuid,
    token_id     uuid,
    grant_id     uuid,
    PRIMARY KEY (workspace_id, row_id)
);

-- The call a run's short-lived key was made for.
ALTER TABLE api_tokens ADD COLUMN call_id uuid;
