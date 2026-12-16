-- A second step after a mailed code: codes from an authenticator app, and recovery codes.
CREATE TABLE account_totp (
    account_id   uuid PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    -- The shared secret, sealed by the token vault.
    key_version  int NOT NULL,
    nonce        bytea NOT NULL,
    sealed       bytea NOT NULL,
    -- Null while the person has not yet typed a first code: the second step is then off.
    confirmed_at timestamptz,
    -- The time step of the last code accepted, so that no code works twice.
    last_step    bigint,
    created_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE recovery_codes (
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    code_hash  bytea NOT NULL,
    used_at    timestamptz,
    PRIMARY KEY (account_id, code_hash)
);

-- A sign-in waiting for its second step.
CREATE TABLE second_factor_tickets (
    token_hash bytea PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    attempts   smallint NOT NULL DEFAULT 0,
    expires_at timestamptz NOT NULL
);
CREATE INDEX second_factor_tickets_expiry ON second_factor_tickets (expires_at);
