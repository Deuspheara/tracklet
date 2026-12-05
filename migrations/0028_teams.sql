-- Microsoft Teams (ADR 0035). Server-only: nothing here is synced.

-- The Teams channels a connection's bot is in, as Teams' requests told of them: where to post
-- (`service_url`, the Bot Connector's address for that tenant, from a verified request) and the
-- names to show. A channel a team may choose is also a `connection_streams` row, by the same id.
CREATE TABLE teams_channels (
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    channel       text        NOT NULL,
    team          text        NOT NULL,
    team_name     text,
    channel_name  text,
    service_url   text        NOT NULL,
    seen_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (connection_id, channel)
);
CREATE INDEX teams_channels_team ON teams_channels (connection_id, team);
