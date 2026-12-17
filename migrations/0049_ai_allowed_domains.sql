-- Hosts a workspace trusts in what agents write and say, besides the server and its forges.
ALTER TABLE ai_settings ADD COLUMN allowed_domains text[] NOT NULL DEFAULT '{}';
