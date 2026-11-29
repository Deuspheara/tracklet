-- Settings can list and revoke invitations and API / agent tokens: both need a public id that is
-- not derived from the secret. Revoking deletes the row, so older replicas reject it too.
ALTER TABLE api_tokens ADD COLUMN id uuid NOT NULL DEFAULT gen_random_uuid();
CREATE UNIQUE INDEX api_tokens_id_idx ON api_tokens (id);
CREATE INDEX api_tokens_workspace_idx ON api_tokens (workspace_id) WHERE workspace_id IS NOT NULL;

ALTER TABLE invitations
    ADD COLUMN id uuid NOT NULL DEFAULT gen_random_uuid(),
    ADD COLUMN created_at timestamptz NOT NULL DEFAULT now(),
    ADD COLUMN invited_by uuid;
CREATE UNIQUE INDEX invitations_id_idx ON invitations (id);
CREATE INDEX invitations_workspace_idx ON invitations (workspace_id) WHERE accepted_at IS NULL;
