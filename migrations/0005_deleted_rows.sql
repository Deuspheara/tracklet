-- Deleted rows that hold collaborative text, kept so that undoing the delete brings back what
-- others wrote at the same time (sync_server/src/engine/restore.rs). Never sent to clients;
-- pruned by log compaction after 30 days.
CREATE TABLE deleted_rows (
    workspace_id uuid NOT NULL,
    model text NOT NULL,
    id uuid NOT NULL,
    fields bytea NOT NULL,
    groups uuid[] NOT NULL,
    deleted_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, model, id)
);
CREATE INDEX deleted_rows_age_idx ON deleted_rows (workspace_id, deleted_at);
