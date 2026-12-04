-- What a mailed code is for: signing in, or confirming that the signed-in person deletes their
-- account ('erase', TRK-172). A code of one purpose is never accepted for the other.
ALTER TABLE magic_links ADD COLUMN purpose text NOT NULL DEFAULT 'sign_in';
