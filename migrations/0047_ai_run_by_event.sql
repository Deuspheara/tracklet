-- A run nobody is in front of (started by an event, not by a person asking): it is given no
-- tool that removes. Whoever starts such a run sets this.
ALTER TABLE ai_runs ADD COLUMN by_event boolean NOT NULL DEFAULT false;
