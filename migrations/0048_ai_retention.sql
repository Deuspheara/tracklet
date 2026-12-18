-- Deleting old actions (TRK-471) looks approvals up by their call and calls by their batch.
CREATE INDEX ai_approvals_call_idx ON ai_approvals (call_id);
CREATE INDEX ai_tool_calls_approval_idx ON ai_tool_calls (approval_id) WHERE approval_id IS NOT NULL;
CREATE INDEX ai_tool_calls_created_idx ON ai_tool_calls (created_at);
-- And whether a chat is still in use, from any of its runs.
CREATE INDEX ai_runs_conversation_idx ON ai_runs ((coalesce(chat, id)), created_at);
