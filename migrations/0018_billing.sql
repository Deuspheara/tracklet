-- What an account's plan includes (ADR 0028). A payment provider writes these rows and requests
-- only read them. There is no payment provider yet: 'mock' rows come from the server's settings.
CREATE TABLE billing_entitlements (
    account_id uuid        PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    -- Who says so: 'mock'.
    provider   text        NOT NULL,
    plan       text        NOT NULL,
    -- Whether the account may start agent runs, which spend the server's model API key.
    agent_runs boolean     NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
