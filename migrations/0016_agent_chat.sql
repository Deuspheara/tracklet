-- A chat is a first run and the runs that followed it: each keeps its own limits and cost.
ALTER TABLE ai_runs ADD COLUMN chat uuid;
-- What the model is writing now, so that it can be watched; gone once the reply is kept.
ALTER TABLE ai_runs ADD COLUMN live jsonb;
CREATE INDEX ai_runs_chat_idx ON ai_runs (chat, created_at) WHERE chat IS NOT NULL;
-- A tool that cannot tell whether it already acted acts at most once.
ALTER TABLE ai_tool_calls ADD COLUMN attempted_at timestamptz;
