-- How many mails the server sent: one row per workspace, kind and day.
-- A mail that belongs to no workspace (sign-in codes, operator alerts) counts under the nil id.
CREATE TABLE mail_counts (
    workspace_id uuid NOT NULL DEFAULT '00000000-0000-0000-0000-000000000000',
    kind         text NOT NULL,
    day          date NOT NULL DEFAULT (now() AT TIME ZONE 'utc')::date,
    sent         bigint NOT NULL DEFAULT 0,
    PRIMARY KEY (workspace_id, kind, day)
);
