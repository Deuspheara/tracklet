-- Slack and Sentry (ADR 0032). Server-only: nothing here is synced.

-- What a connector's resource is called, when its id is not a name (a Slack channel `C…`).
ALTER TABLE connection_streams ADD COLUMN label text;

-- Webhook rows that post through a connection (kind `chat`: a Slack channel; kind `sentry`:
-- Sentry statuses) go with it.
ALTER TABLE webhooks ADD COLUMN connection_id uuid REFERENCES connections ON DELETE CASCADE;
CREATE INDEX webhooks_connection_idx ON webhooks (connection_id) WHERE connection_id IS NOT NULL;

-- The connection a flow is for, when it is not one being made (linking a person to Slack).
ALTER TABLE connect_states ADD COLUMN connection_id uuid;

-- Slack requests already taken: the hash of a signature, or of an event's id. Kept longer than
-- the five minutes a signature is good for.
CREATE TABLE slack_requests (
    key_hash bytea       PRIMARY KEY,
    seen_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX slack_requests_seen_idx ON slack_requests (seen_at);

-- A person of a chat product linked to a Tracklet account, by signing in to that product from
-- Tracklet. `upto`: the newest notification (`created_at`, ms) sent to them.
CREATE TABLE chat_identities (
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    external_user text        NOT NULL,
    account_id    uuid        NOT NULL,
    workspace_id  uuid        NOT NULL,
    name          text        NOT NULL,
    upto          bigint      NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (connection_id, external_user)
);
CREATE UNIQUE INDEX chat_identities_account ON chat_identities (connection_id, account_id);
CREATE INDEX chat_identities_by_account ON chat_identities (account_id);

-- Which kinds of notification a person has sent to them in a chat product; no row means all.
CREATE TABLE chat_prefs (
    workspace_id uuid   NOT NULL,
    user_id      uuid   NOT NULL,
    provider     text   NOT NULL,
    kinds        bigint NOT NULL,
    PRIMARY KEY (workspace_id, user_id, provider)
);

-- A Sentry issue linked to a Tracklet issue. `created`: the Tracklet issue was made from it, and
-- so follows its status.
CREATE TABLE sentry_issue_links (
    connection_id uuid        NOT NULL REFERENCES connections ON DELETE CASCADE,
    sentry_issue  text        NOT NULL,
    issue_id      uuid        NOT NULL,
    workspace_id  uuid        NOT NULL,
    project       text        NOT NULL,
    created       boolean     NOT NULL,
    -- The status Tracklet last set on the Sentry issue, and when: Sentry's echo of it is not
    -- taken for news (a person may have reopened the issue meanwhile).
    told          text,
    told_at       timestamptz,
    linked_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (connection_id, sentry_issue, issue_id)
);
CREATE INDEX sentry_issue_links_issue ON sentry_issue_links (issue_id);
-- One issue made from each Sentry issue, however often Sentry asks.
CREATE UNIQUE INDEX sentry_issue_links_created ON sentry_issue_links (connection_id, sentry_issue)
    WHERE created;
