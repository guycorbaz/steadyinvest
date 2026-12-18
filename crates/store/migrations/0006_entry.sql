-- Entry of figures and judgments: the editing sessions (the lock of AD-8), and what each revision
-- of a study records about the entry that made it. Every table is history: records are added,
-- never changed.

-- An editing session, from the taking of a lock (E03-REQ-31, E03-REQ-34). Each write names the
-- token of the session that is still open.
CREATE TABLE study_edit_sessions (
    id         uuid PRIMARY KEY,
    study_id   uuid NOT NULL REFERENCES studies (id),
    member_id  uuid NOT NULL REFERENCES members (id),
    token      uuid NOT NULL UNIQUE,
    started_at timestamptz NOT NULL
);
CREATE INDEX study_edit_sessions_by_study ON study_edit_sessions (study_id, started_at DESC);

-- The end of an editing session: `finished` by its holder, `replaced` when the holder took the
-- lock again.
CREATE TABLE study_edit_session_ends (
    session_id uuid PRIMARY KEY REFERENCES study_edit_sessions (id),
    ended_at   timestamptz NOT NULL,
    reason     text NOT NULL CHECK (reason IN ('finished', 'replaced')),
    ended_by   uuid NOT NULL REFERENCES members (id)
);

-- The session of an entry, what it changed (`judgment:judged_avg_high_pe`, `tag:sales:2024`…), the
-- revision that an undo restores (E03-REQ-67), and for each judgment its author, date, revision
-- and method version (E03-REQ-50).
ALTER TABLE study_revisions
    ADD COLUMN session_id uuid REFERENCES study_edit_sessions (id),
    ADD COLUMN target     text,
    ADD COLUMN undoes     integer,
    ADD COLUMN basis      jsonb NOT NULL DEFAULT '{}';

-- The tag of a cell in this revision (E03-REQ-39 to 43): none, to review or validated.
ALTER TABLE study_revision_facts
    ADD COLUMN tag text CHECK (tag IN ('to_review', 'validated'));
