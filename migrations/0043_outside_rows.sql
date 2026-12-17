-- Rows written with text from outside the workspace (mail, Slack, Sentry).
CREATE TABLE outside_rows (
    workspace_id uuid NOT NULL,
    row_id       uuid NOT NULL,
    PRIMARY KEY (workspace_id, row_id)
);

-- A read whose result held such text: the writes of its chat then wait for a person.
ALTER TABLE ai_tool_calls ADD COLUMN outside boolean NOT NULL DEFAULT false;
