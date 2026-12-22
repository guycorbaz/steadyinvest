-- The archiving of a study and its bringing back (E03-REQ-187 to 199, owner decisions of
-- 2026-12-22). History: records are added, never changed (INV-4); the latest record of a study
-- says whether it is archived. Nothing of the study is changed or erased.

CREATE TABLE study_archive_events (
    id          uuid PRIMARY KEY,
    study_id    uuid NOT NULL REFERENCES studies (id),
    -- `true`: archived; `false`: brought back.
    archived    boolean NOT NULL,
    member_id   uuid NOT NULL REFERENCES members (id),
    happened_at timestamptz NOT NULL,
    -- The member's reason for an archiving, if any (E03-REQ-187).
    reason      text CHECK (char_length(reason) BETWEEN 1 AND 500),
    -- A bringing back by the recording of a portfolio entry (E03-REQ-198): the entry. Its reason
    -- is « brought back automatically: security bought », which the page writes.
    entry_id    uuid REFERENCES portfolio_entries (id),
    CHECK (archived OR reason IS NULL),
    CHECK (NOT archived OR entry_id IS NULL)
);
CREATE INDEX study_archive_events_by_study ON study_archive_events (study_id, happened_at DESC, id DESC);

-- The studies archived now, with their latest archiving: what the list, the runs and the watchlist
-- leave out (E03-REQ-193, 195). Nobody writes to it.
CREATE VIEW archived_studies AS
    SELECT l.study_id, l.member_id, l.happened_at, l.reason
    FROM (SELECT DISTINCT ON (study_id) study_id, archived, member_id, happened_at, reason
          FROM study_archive_events ORDER BY study_id, happened_at DESC, id DESC) l
    WHERE l.archived;
