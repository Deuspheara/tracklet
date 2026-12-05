-- A workspace being deleted (TRK-195): from this moment it is shown and opened nowhere, and a
-- deletion that stopped part way is finished by the next attempt. The row goes last.
ALTER TABLE workspaces_index ADD COLUMN deleting_at timestamptz;
