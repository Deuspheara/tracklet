-- Phones that take push notifications: one row for each signed-in app that asked. Signing the
-- session out removes the row, and with it the delivery.
CREATE TABLE push_devices (
    session_id uuid        PRIMARY KEY REFERENCES api_tokens (id) ON DELETE CASCADE,
    account_id uuid        NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    platform   text        NOT NULL CHECK (platform IN ('ios', 'android')),
    token      text        NOT NULL,
    -- A development build of the iOS app is reached through Apple's other host.
    sandbox    boolean     NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now()
);
-- A phone's token belongs to whoever registered it last.
CREATE UNIQUE INDEX push_devices_token ON push_devices (platform, token);
CREATE INDEX push_devices_account ON push_devices (account_id);

-- How far one device has been told of one workspace: the newest `created_at` pushed to it, in ms.
CREATE TABLE push_cursors (
    session_id   uuid   NOT NULL REFERENCES push_devices (session_id) ON DELETE CASCADE,
    workspace_id uuid   NOT NULL,
    upto         bigint NOT NULL,
    PRIMARY KEY (session_id, workspace_id)
);

-- Which kinds of notification a person has pushed in a workspace; no row means all of them.
CREATE TABLE push_prefs (
    workspace_id uuid   NOT NULL,
    user_id      uuid   NOT NULL,
    kinds        bigint NOT NULL,
    PRIMARY KEY (workspace_id, user_id)
);
