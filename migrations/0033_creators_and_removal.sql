-- Who made the shared objects that have no creator field, so a member can delete their own and
-- nobody else's. Server-only: never synced to apps.
CREATE TABLE row_authors (
    workspace_id uuid NOT NULL,
    model        text NOT NULL,
    row_id       uuid NOT NULL,
    user_id      uuid NOT NULL,
    PRIMARY KEY (workspace_id, model, row_id)
);

-- From the change log, as far back as it still goes. An older row has no known maker: only an
-- admin can delete it.
INSERT INTO row_authors (workspace_id, model, row_id, user_id)
SELECT DISTINCT ON (workspace_id, model, model_id) workspace_id, model, model_id, actor_id
FROM sync_actions
WHERE action = 0 AND model IN ('project', 'label', 'initiative', 'milestone', 'cycle',
                               'issue_template', 'workflow_state')
ORDER BY workspace_id, model, model_id, sync_id;

-- Who added each agent: it never reaches further than that person.
CREATE TABLE agent_creators (
    workspace_id uuid NOT NULL,
    agent_id     uuid NOT NULL,
    created_by   uuid NOT NULL,
    PRIMARY KEY (workspace_id, agent_id)
);
CREATE INDEX agent_creators_by_creator ON agent_creators (workspace_id, created_by);

INSERT INTO agent_creators (workspace_id, agent_id, created_by)
SELECT DISTINCT ON (s.workspace_id, s.model_id) s.workspace_id, s.model_id, s.actor_id
FROM sync_actions s
JOIN accounts a ON a.id = s.model_id AND a.kind = 1
WHERE s.model = 'user' AND s.action = 0 AND s.actor_id <> s.model_id
ORDER BY s.workspace_id, s.model_id, s.sync_id;

-- Losing the workspace role cuts what was issued for it, however it was removed. Checked at
-- commit, as a change of role rewrites the membership's references.
CREATE FUNCTION cut_removed_access(workspace uuid, account uuid) RETURNS void
LANGUAGE plpgsql AS $$
BEGIN
    -- A workspace being erased keeps its keys until the erasure takes them, so that they are
    -- told the workspace is going rather than that they are unknown.
    IF holds_role(workspace, account) OR EXISTS (
        SELECT 1 FROM workspaces_index w
        WHERE w.workspace_id = workspace AND w.deleting_at IS NOT NULL
    ) THEN
        RETURN;
    END IF;
    DELETE FROM api_tokens t
    WHERE t.workspace_id = workspace
      AND (t.account_id = account
           OR t.account_id IN (SELECT c.agent_id FROM agent_creators c
                               WHERE c.workspace_id = workspace AND c.created_by = account));
    DELETE FROM oauth_grants g WHERE g.workspace_id = workspace AND g.account_id = account;
    DELETE FROM chat_identities i WHERE i.workspace_id = workspace AND i.account_id = account;
    DELETE FROM push_cursors c
    USING push_devices d
    WHERE c.workspace_id = workspace AND d.session_id = c.session_id AND d.account_id = account;
    -- Neither an invitation to them nor one they sent brings anyone in afterwards.
    DELETE FROM invitations i
    WHERE i.workspace_id = workspace AND i.accepted_at IS NULL
      AND (i.invited_by = account
           OR lower(i.email) = (SELECT lower(a.email) FROM accounts a WHERE a.id = account));
END $$;

CREATE FUNCTION membership_ref_removed() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM cut_removed_access(OLD.workspace_id, OLD.value);
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER membership_removed
    AFTER DELETE ON entity_refs
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    WHEN (OLD.model = 'membership' AND OLD.field = 'user_id')
    EXECUTE FUNCTION membership_ref_removed();
