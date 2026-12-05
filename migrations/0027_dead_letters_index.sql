-- A connection's latest skipped items (TRK-232): the connection page reads the newest 20 of each
-- connection, in this order, on every visit. The table is small, so a plain index is enough.
CREATE INDEX sync_dead_letters_latest_idx
    ON sync_dead_letters (connection_id, created_at DESC, id DESC);
