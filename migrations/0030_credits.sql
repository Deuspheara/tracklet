-- Credits and storage (TRK-294). Nothing here limits anyone while BILLING is off.

-- AI credit of one account, in millionths of a US dollar of model cost.
CREATE TABLE ai_wallets (
    account_id   uuid    PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    -- The month (UTC) `used_micro` counts: the allowance starts anew each month.
    period       date    NOT NULL,
    used_micro   bigint  NOT NULL DEFAULT 0,
    -- Bought credit, which carries over. Below zero after a turn that cost more than was left.
    bought_micro bigint  NOT NULL DEFAULT 0
);

-- What the payment provider calls an account, and the newest news of its subscription.
CREATE TABLE billing_customers (
    account_id      uuid   PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    customer_id     text,
    subscription_id text,
    event_at        bigint NOT NULL DEFAULT 0
);

-- Provider events already applied.
CREATE TABLE billing_events (
    id         text        PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Every stored upload, by who uploaded it: what the storage quota adds up.
CREATE TABLE storage_files (
    s3_key       text        PRIMARY KEY,
    workspace_id uuid        NOT NULL,
    account_id   uuid        NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    size         bigint      NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX storage_files_account_idx ON storage_files (account_id);
CREATE INDEX storage_files_workspace_idx ON storage_files (workspace_id);
