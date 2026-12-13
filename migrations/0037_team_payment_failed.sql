-- Whether the provider last said a payment of the team's subscription failed and is still due.
ALTER TABLE billing_teams ADD COLUMN payment_failed boolean NOT NULL DEFAULT false;
