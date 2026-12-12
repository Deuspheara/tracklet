-- Whether an account still has a role in a workspace: a membership row with no team. The
-- `workspace_members` row says they joined, and outlives the role.
CREATE FUNCTION holds_role(workspace uuid, account uuid) RETURNS boolean
LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM entity_refs u
        WHERE u.workspace_id = workspace AND u.model = 'membership'
          AND u.field = 'user_id' AND u.value = account
          AND NOT EXISTS (
              SELECT 1 FROM entity_refs t
              WHERE t.workspace_id = workspace AND t.model = 'membership'
                AND t.field = 'team_id' AND t.id = u.id))
$$;
