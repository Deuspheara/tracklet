-- `unlisted_at`: since when a stored file has not counted against the storage quota, because nothing
-- is attached to it. It is still kept: a client may attach it late.
-- `removed_at`: when the row that named it was deleted. Only such a file is ever erased, well after
-- that. NULL for an upload never attached and for files left over from before these columns.
ALTER TABLE storage_files ADD COLUMN unlisted_at timestamptz, ADD COLUMN removed_at timestamptz;
