-- Limits a workspace sets for its agents within the operator's maximums, and what each run used
-- of the money and time ones.

-- By name (`run_cost_cents`, `run_minutes`, ...); what is not named takes the default.
ALTER TABLE ai_settings
    ADD COLUMN limits jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(limits) = 'object');

ALTER TABLE ai_runs
    -- The first turn: the run's clock. Time its approvals waited for a person is not counted.
    ADD COLUMN started_at     timestamptz,
    -- Millionths of a US dollar, at the list price of the model that answered.
    ADD COLUMN cost_micro_usd bigint NOT NULL DEFAULT 0,
    -- The limit that ended the run, by name.
    ADD COLUMN stopped_by     text;
