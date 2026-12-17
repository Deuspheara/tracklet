-- Addresses nothing is mailed to any more because they bounced or their owner complained.
-- Sign-in and erase codes are not held back by it.
CREATE TABLE mail_suppressed (
    address text PRIMARY KEY,           -- lower case
    reason  text NOT NULL,              -- bounce | complaint
    since   timestamptz NOT NULL DEFAULT now()
);
