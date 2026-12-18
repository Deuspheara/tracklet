-- A password is optional: a mailed code always works. Only its argon2id hash is kept.
CREATE TABLE account_passwords (
    account_id uuid PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    hash       text NOT NULL,
    changed_at timestamptz NOT NULL DEFAULT now()
);
