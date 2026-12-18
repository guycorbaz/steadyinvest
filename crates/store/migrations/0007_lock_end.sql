-- A lock that ends without its holder (E03-REQ-54 to 63): the input of each editing session, and
-- two more reasons for an end. Every table is history: records are added, never changed.

-- An activity signal of the holder's page: a key typed, a line dragged, "Keep editing"
-- (E03-REQ-54). With the session's revisions, it is the input that keeps a lock (E03-REQ-55).
CREATE TABLE study_edit_activity (
    session_id uuid NOT NULL REFERENCES study_edit_sessions (id),
    at         timestamptz NOT NULL
);
CREATE INDEX study_edit_activity_by_session ON study_edit_activity (session_id, at DESC);

-- `idle`: 15 minutes without input, ended by nobody (E03-REQ-57). `administrator`: ended by an
-- administrator, who is named (E03-REQ-61).
ALTER TABLE study_edit_session_ends DROP CONSTRAINT study_edit_session_ends_reason_check;
ALTER TABLE study_edit_session_ends ALTER COLUMN ended_by DROP NOT NULL;
ALTER TABLE study_edit_session_ends
    ADD CONSTRAINT study_edit_session_ends_reason_check
        CHECK (reason IN ('finished', 'replaced', 'idle', 'administrator')),
    ADD CONSTRAINT study_edit_session_ends_by_check CHECK ((reason = 'idle') = (ended_by IS NULL));

-- The last input of the open session is read on every poll, read and write of a study: its
-- revisions by session, newest first (the signals have their index above).
CREATE INDEX study_revisions_by_session ON study_revisions (session_id, created_at DESC);
