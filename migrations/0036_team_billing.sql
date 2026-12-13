-- A workspace's subscription with a number of seats, and who holds them.

CREATE TABLE billing_teams (
    workspace_id    uuid    PRIMARY KEY,
    -- The workspace's own customer at the provider: never a person's.
    customer_id     text    UNIQUE,
    subscription_id text,
    item_id         text,
    -- The seats the subscription has now.
    quantity        integer NOT NULL DEFAULT 0,
    -- Whether the provider last said the subscription runs, at the seat's price.
    running         boolean NOT NULL DEFAULT false,
    event_at        bigint  NOT NULL DEFAULT 0,
    -- The paid period (Unix seconds), and the subscription it was paid for.
    period_sub      text,
    period_start    bigint,
    period_end      bigint,
    -- The most seats paid for in that period, the AI credit that pays for, and what of it the
    -- seated members have used.
    paid_seats      integer NOT NULL DEFAULT 0,
    pool_micro      bigint  NOT NULL DEFAULT 0,
    spent_micro     bigint  NOT NULL DEFAULT 0,
    plan_session    text,
    opening         timestamptz
);

CREATE TABLE billing_seats (
    workspace_id uuid        NOT NULL,
    account_id   uuid        NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    given_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, account_id)
);
CREATE INDEX billing_seats_account_idx ON billing_seats (account_id);

-- The workspace whose seat gives `account` the plan now, if any: the subscription runs, its
-- period is paid and not charged back, the account is still a member, and the seat is one of
-- the paid number (the oldest first, should there ever be more holders than seats).
CREATE FUNCTION billing_team_of(account uuid) RETURNS uuid
    LANGUAGE sql STABLE AS $$
    SELECT s.workspace_id
    FROM billing_seats s
    JOIN billing_teams t ON t.workspace_id = s.workspace_id
    WHERE s.account_id = account
      AND t.running AND t.period_sub = t.subscription_id
      AND holds_role(s.workspace_id, account)
      AND (SELECT count(*) FROM billing_seats o
           WHERE o.workspace_id = s.workspace_id
             AND (o.given_at, o.account_id) <= (s.given_at, s.account_id))
          -- A number Stripe has but nobody paid for seats nobody.
          <= least(t.quantity, t.paid_seats)
      AND NOT EXISTS (
          SELECT 1 FROM billing_invoices i JOIN billing_payments p ON p.payment = i.payment
          WHERE i.subscription = t.subscription_id
            AND p.disputed AND p.disputed_at >= t.period_start)
    ORDER BY (t.pool_micro > t.spent_micro) DESC, s.given_at, s.workspace_id
    LIMIT 1
$$;

-- Now also the period of a seat. An own subscription that ended no longer names one.
CREATE OR REPLACE FUNCTION billing_period(account uuid, plan boolean) RETURNS date
    LANGUAGE sql STABLE AS $$
    SELECT coalesce(
        (SELECT (to_timestamp(max(i.period_start)) AT TIME ZONE 'utc')::date
         FROM billing_customers c
         JOIN billing_invoices i
             ON i.account_id = c.account_id AND i.subscription = c.subscription_id
         WHERE c.account_id = account AND plan AND c.running),
        (SELECT (to_timestamp(t.period_start) AT TIME ZONE 'utc')::date
         FROM billing_teams t
         WHERE plan AND t.workspace_id = billing_team_of(account)),
        date_trunc('month', now() AT TIME ZONE 'utc')::date)
$$;

-- A member who is removed gives their seat back. Checked at commit, as a change of role
-- rewrites the membership's references.
CREATE FUNCTION billing_seat_removed() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NOT holds_role(OLD.workspace_id, OLD.value) THEN
        DELETE FROM billing_seats
        WHERE workspace_id = OLD.workspace_id AND account_id = OLD.value;
    END IF;
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER billing_seat_removed
    AFTER DELETE ON entity_refs
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    WHEN (OLD.model = 'membership' AND OLD.field = 'user_id')
    EXECUTE FUNCTION billing_seat_removed();
