-- What people reported as breaking the rules (TRK-283). Server-only: nothing here is synced.
-- `snapshot` is the reported text as it was then, so that an edit or a delete does not lose it.
-- Rows are removed after 12 months, with the workspace, or with their reporter's account.
CREATE TABLE content_reports (
    id           uuid        PRIMARY KEY,
    workspace_id uuid        NOT NULL,
    reporter_id  uuid        NOT NULL,
    author_id    uuid        NOT NULL,
    issue_id     uuid        NOT NULL,
    comment_id   uuid,
    reason       text        NOT NULL CHECK (reason IN ('abuse', 'spam', 'illegal', 'other')),
    note         text        NOT NULL,
    snapshot     text        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    -- When it was mailed to whoever runs the server; empty until then.
    mailed_at    timestamptz
);
CREATE INDEX content_reports_reporter ON content_reports (reporter_id, created_at);
CREATE INDEX content_reports_workspace ON content_reports (workspace_id);
CREATE INDEX content_reports_unmailed ON content_reports (created_at) WHERE mailed_at IS NULL;
