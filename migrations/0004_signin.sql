-- Email sign-in (TRK-36). One row per request: a long link token and a short typed code, both
-- stored as hashes, sharing one expiry and one use.
ALTER TABLE magic_links
    ADD COLUMN code_hash bytea,
    ADD COLUMN attempts smallint NOT NULL DEFAULT 0,
    ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
CREATE INDEX magic_links_email_idx ON magic_links (email) WHERE used_at IS NULL;

-- Fixed-window request counters of the unauthenticated auth endpoints, shared by all replicas.
-- `bucket` is `<action>:ip:<address>` or `<action>:email:<hash>`: no plain email is stored.
CREATE TABLE auth_throttle (
    bucket       text        NOT NULL,
    window_start timestamptz NOT NULL,
    hits         integer     NOT NULL,
    PRIMARY KEY (bucket, window_start)
);
