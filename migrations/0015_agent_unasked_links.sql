-- Whether agents may link pull requests, and post the comment that comes with a link, without
-- asking a person.
ALTER TABLE ai_settings
    ADD COLUMN link_without_approval boolean NOT NULL DEFAULT false;
