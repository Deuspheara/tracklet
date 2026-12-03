-- Which of a connector's resources (repositories, later channels and projects) a team takes
-- (ADR 0030). A team without a row takes all of them, as before. Server-only: nothing is synced.
CREATE TABLE team_resources (
    workspace_id uuid        NOT NULL,
    provider     text        NOT NULL,
    team_id      uuid        NOT NULL,
    -- As the connector names them; compared without case.
    resources    text[]      NOT NULL,
    updated_by   uuid        NOT NULL,
    updated_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, provider, team_id)
);
