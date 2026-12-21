-- Each fetch of a company by a member (epic 4, story 4): it clears the cause of the last failed
-- update of the security and the mark "not found", even when the profile did not change and no
-- profile record was added.
CREATE TABLE security_fetches (
    id          uuid PRIMARY KEY,
    security_id uuid NOT NULL REFERENCES securities (id),
    -- None for a fetch recorded without a member, as in tests of the store.
    member_id   uuid REFERENCES members (id),
    fetched_at  timestamptz NOT NULL
);
CREATE INDEX security_fetches_by_security ON security_fetches (security_id, fetched_at DESC);

-- The last updates of a security are read on each read of the watchlist, of a study and at the
-- start of each phase of a run: its results, newest run first.
CREATE INDEX run_results_by_security ON run_results (security_id);
