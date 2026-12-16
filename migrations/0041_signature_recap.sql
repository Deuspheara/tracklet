-- Who prepared and who validated a change, and what an agent says of its own run (TRK-444).
-- Additive: calls made before this have none of it, and none is made up for them.
-- The person changed the input before approving.
ALTER TABLE ai_approvals ADD COLUMN edited boolean NOT NULL DEFAULT false;
-- How the gate let a call through without asking: on its own, or under the batch of this approval.
ALTER TABLE ai_tool_calls ADD COLUMN unasked boolean;
ALTER TABLE ai_tool_calls ADD COLUMN approval_id uuid;
-- What the agent declares it left undone or is unsure of. Never synced to apps.
ALTER TABLE ai_runs ADD COLUMN recap jsonb;
