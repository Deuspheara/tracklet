-- A signed-in browser lets the desktop app in: a code that lasts two minutes, answered only
-- with the secret behind the app's challenge. It dies with the browser session that made it.
CREATE TABLE app_grants (
    code_hash  bytea PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES api_tokens (id) ON DELETE CASCADE,
    challenge  text NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX app_grants_session ON app_grants (session_id);
CREATE INDEX app_grants_expiry ON app_grants (expires_at);
