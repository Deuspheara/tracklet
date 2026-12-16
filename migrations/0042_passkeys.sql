-- Sign-in with a key held by the person's device (WebAuthn): passkeys, which the person makes and
-- manages, and restore keys, which the Android app makes so that a new phone is signed in again.
CREATE TABLE credentials (
    id            uuid PRIMARY KEY,
    account_id    uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    kind          text NOT NULL CHECK (kind IN ('passkey', 'restore')),
    credential_id bytea NOT NULL UNIQUE,
    -- The public key, its counter and backup flags, as the library keeps them.
    data          jsonb NOT NULL,
    name          text NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    last_used_at  timestamptz
);
CREATE INDEX credentials_account ON credentials (account_id);

-- One question asked of a device. It is answered once, within minutes, by any replica.
CREATE TABLE auth_challenges (
    id         uuid PRIMARY KEY,
    account_id uuid REFERENCES accounts(id) ON DELETE CASCADE,
    purpose    text NOT NULL,
    state      jsonb NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX auth_challenges_expiry ON auth_challenges (expires_at);

ALTER TABLE api_tokens
    -- How and when a session was opened; absent for tokens and for older sessions.
    ADD COLUMN auth_method text,
    ADD COLUMN authed_at timestamptz,
    -- The key that opened the session: removing the key ends it.
    ADD COLUMN credential_id uuid REFERENCES credentials(id) ON DELETE CASCADE,
    -- The restore key of the device holding the session: signing out removes it.
    ADD COLUMN restore_key_id uuid REFERENCES credentials(id) ON DELETE SET NULL;
CREATE INDEX api_tokens_credential ON api_tokens (credential_id) WHERE credential_id IS NOT NULL;
CREATE INDEX api_tokens_restore_key ON api_tokens (restore_key_id) WHERE restore_key_id IS NOT NULL;
