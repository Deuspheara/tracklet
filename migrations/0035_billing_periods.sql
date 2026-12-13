-- What selling needs beyond TRK-294's tables.

ALTER TABLE billing_customers
    -- Whether the provider last said the subscription runs, at the plan's price.
    ADD COLUMN running boolean NOT NULL DEFAULT false,
    -- The plan's last payment page, closed before another is opened.
    ADD COLUMN plan_session text,
    -- A payment page is being opened since then.
    ADD COLUMN opening timestamptz;

-- The invoices of subscriptions, as the provider told of them, in any order.
CREATE TABLE billing_invoices (
    invoice      text   PRIMARY KEY,
    account_id   uuid   REFERENCES accounts (id) ON DELETE CASCADE,
    subscription text,
    -- When the billing period this paid invoice opened began (Unix seconds). NULL: it opened none.
    period_start bigint,
    -- The payment that paid it (`pi_…`), by which a chargeback finds it.
    payment      text
);
CREATE INDEX billing_invoices_subscription_idx ON billing_invoices (subscription);
CREATE INDEX billing_invoices_payment_idx ON billing_invoices (payment);
CREATE INDEX billing_invoices_account_idx ON billing_invoices (account_id);

-- The period `ai_wallets.used_micro` counts for an account: the one that is paid for with the
-- plan, the calendar month (UTC) without one.
CREATE FUNCTION billing_period(account uuid, plan boolean) RETURNS date
    LANGUAGE sql STABLE AS $$
    SELECT coalesce(
        (SELECT (to_timestamp(max(i.period_start)) AT TIME ZONE 'utc')::date
         FROM billing_customers c
         JOIN billing_invoices i
             ON i.account_id = c.account_id AND i.subscription = c.subscription_id
         WHERE c.account_id = account AND plan),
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
