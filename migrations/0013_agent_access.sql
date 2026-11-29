-- Who may have an agent read and link the pull requests of a workspace's connected
-- repositories. Admins and owners always may.
--   github_teams: also members of a team GitHub is switched on for
--   members:      also every member
--   admins:       nobody else
-- Guests never may.

ALTER TABLE ai_settings
    ADD COLUMN pull_request_access text NOT NULL DEFAULT 'github_teams'
        CHECK (pull_request_access IN ('github_teams', 'members', 'admins'));
