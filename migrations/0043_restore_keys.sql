-- The passkey a restore key descends from: the one that opened the session which made it, or that
-- session's own ancestor. Removing that passkey removes the restore key too.
ALTER TABLE credentials
    ADD COLUMN origin_id uuid REFERENCES credentials (id) ON DELETE CASCADE;
CREATE INDEX credentials_origin ON credentials (origin_id) WHERE origin_id IS NOT NULL;
