-- Issues from email (TRK-183). Server-only: no synced model changes.

-- Each team's address: `<local_part>@INBOUND_DOMAIN`, random so that strangers cannot guess it.
CREATE TABLE inbound_addresses (
    team_id uuid PRIMARY KEY,
    workspace_id uuid NOT NULL,
    local_part text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX inbound_addresses_workspace ON inbound_addresses (workspace_id);

-- The `Reply-To` of a notification mail about one issue: `reply+<token>@INBOUND_DOMAIN`, one per
-- mail. Only the token's SHA-256 is kept. A reply becomes a comment only from the person the mail
-- went to.
CREATE TABLE inbound_reply_tokens (
    token_hash bytea PRIMARY KEY,
    workspace_id uuid NOT NULL,
    issue_id uuid NOT NULL,
    user_id uuid NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX inbound_reply_tokens_user ON inbound_reply_tokens (user_id);

-- What became of each mail, kept 30 days: seen once (a hash of its Message-ID, the team or reply
-- address, the sender and whether it was vouched for), and counted for the team's admins. Neither
-- the mail nor its sender is kept.
CREATE TABLE inbound_mails (
    message_hash bytea PRIMARY KEY,
    workspace_id uuid,
    team_id uuid,
    outcome text NOT NULL,
    received_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX inbound_mails_workspace ON inbound_mails (workspace_id, received_at);
