-- The last updates of a security are read on each read of the watchlist, of a study and at the
-- start of each phase of a run (epic 4, story 4): its results, newest run first.
CREATE INDEX run_results_by_security ON run_results (security_id);
