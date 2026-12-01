-- What a subscription of the public API listens for, beyond its events and team (ADR 0029).
-- Empty means everything. Server-only: nothing here is synced.
ALTER TABLE webhooks ADD COLUMN actions  text[] NOT NULL DEFAULT '{}';
ALTER TABLE webhooks ADD COLUMN states   text[] NOT NULL DEFAULT '{}';
ALTER TABLE webhooks ADD COLUMN statuses text[] NOT NULL DEFAULT '{}';
ALTER TABLE webhooks ADD COLUMN changed  text[] NOT NULL DEFAULT '{}';
