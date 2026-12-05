-- Link previews (TRK-183): what an allow-listed provider said of a link, kept per workspace (so
-- one workspace learns nothing of another's links) and asked again after a day, or an hour when
-- the provider had no preview. Server-only: no synced model changes.
CREATE TABLE link_previews (
    workspace_id uuid NOT NULL,
    -- SHA-256 of the link as the provider is asked about it.
    url_hash bytea NOT NULL,
    -- Names the thumbnail route.
    id uuid NOT NULL UNIQUE,
    url text NOT NULL,
    found boolean NOT NULL,
    provider text NOT NULL,
    title text,
    author text,
    thumbnail_url text,
    fetched_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, url_hash)
);
