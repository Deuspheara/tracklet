-- What selling needs beyond TRK-294's tables.

ALTER TABLE billing_customers
    -- When the billing period that is paid for began (Unix seconds, as the provider says it).
    ADD COLUMN period_start bigint,
    -- The plan's last payment page, closed before another is opened.
    ADD COLUMN plan_session text,
    -- A payment page is being opened since then.
    ADD COLUMN opening timestamptz;

-- The period `ai_wallets.used_micro` counts for an account: the one that is paid for with the
-- plan, the calendar month (UTC) without one.
CREATE FUNCTION billing_period(account uuid, plan boolean) RETURNS date
    LANGUAGE sql STABLE AS $$
    SELECT coalesce(
        (SELECT (to_timestamp(period_start) AT TIME ZONE 'utc')::date
         FROM billing_customers WHERE account_id = account AND plan),
        date_trunc('month', now() AT TIME ZONE 'utc')::date)
$$;

-- What a one-time payment gave, and what was taken back of it since.
CREATE TABLE billing_payments (
    -- The provider's payment (`pi_…`). News of a refund may come before news of the payment.
    payment       text    PRIMARY KEY,
    account_id    uuid    REFERENCES accounts (id) ON DELETE CASCADE,
    granted_micro bigint  NOT NULL DEFAULT 0,
    -- The share of the payment refunded so far, in millionths.
    refunded_ppm  bigint  NOT NULL DEFAULT 0,
    disputed      boolean NOT NULL DEFAULT false,
    disputed_at   bigint  NOT NULL DEFAULT 0,
    -- The credit that is due back, and what of it could still be taken from the account.
    due_micro     bigint  NOT NULL DEFAULT 0,
    taken_micro   bigint  NOT NULL DEFAULT 0
);
CREATE INDEX billing_payments_account_idx ON billing_payments (account_id);
