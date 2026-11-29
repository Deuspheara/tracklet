-- How far each person's notifications have been looked at for email (the newest
-- `created_at`, in ms): what is older is never mailed.
CREATE TABLE email_cursors (
    workspace_id uuid   NOT NULL,
    user_id      uuid   NOT NULL,
    upto         bigint NOT NULL,
    PRIMARY KEY (workspace_id, user_id)
);
