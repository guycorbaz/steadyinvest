-- Notes and concerns of members on a study (E03-REQ-106 to 111). A note needs no lock and never
-- changes the study. History: records are added, never changed (INV-4).

-- A signed note. "Correct" writes a new note that names the earlier one (E03-REQ-108); a note is
-- corrected once, by the next one. A note marked `concern` stays beside the verdict until it is
-- withdrawn (E03-REQ-109).
CREATE TABLE study_notes (
    id         uuid PRIMARY KEY,
    study_id   uuid NOT NULL REFERENCES studies (id),
    author_id  uuid NOT NULL REFERENCES members (id),
    created_at timestamptz NOT NULL,
    body       text NOT NULL CHECK (length(body) BETWEEN 1 AND 4000),
    concern    boolean NOT NULL,
    corrects   uuid UNIQUE REFERENCES study_notes (id)
);
CREATE INDEX study_notes_by_study ON study_notes (study_id, created_at);

-- The withdrawal of a concern (E03-REQ-110, E03-REQ-111): by its author, or by an administrator
-- when the author's account is closed. The note stays.
CREATE TABLE study_concern_withdrawals (
    note_id      uuid PRIMARY KEY REFERENCES study_notes (id),
    withdrawn_by uuid NOT NULL REFERENCES members (id),
    withdrawn_at timestamptz NOT NULL
);
