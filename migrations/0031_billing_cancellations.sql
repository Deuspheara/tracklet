-- What the payment provider must still stop charging for deleted accounts (TRK-294). Random ids
-- and the provider's references only: no name, no address.

-- Deleted accounts. A checkout opened before the deletion can still be paid after it: whatever
-- news of such an account says is running is cancelled.
CREATE TABLE billing_closed (
    account_id uuid        PRIMARY KEY,
    closed_at  timestamptz NOT NULL DEFAULT now()
);

-- A subscription (`sub_…`) to cancel, or a customer (`cus_…`) whose every subscription is.
-- A row goes once the provider confirmed.
CREATE TABLE billing_cancellations (
    target     text        PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    tried_at   timestamptz
);
