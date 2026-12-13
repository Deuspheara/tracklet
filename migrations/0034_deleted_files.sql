-- When a stored file stopped being attached to anything: it no longer counts against the storage
-- quota, and is erased a day later (a deletion can be undone until then). NULL: it counts.
ALTER TABLE storage_files ADD COLUMN unlisted_at timestamptz;
