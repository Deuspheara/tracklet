-- One-off data maintenance the server has already run (e.g. the entity_refs rebuild).
CREATE TABLE maintenance_done (
    task text PRIMARY KEY,
    done_at timestamptz NOT NULL DEFAULT now()
);
