-- Exchange rates and the catch-up of a stopped server (epic 4, story 5).

-- A day of the zone is served by a scheduled run that finished, not by a run that started: one cut
-- with its server leaves the day to run again. The lock of the runs and a check inside the insert
-- keep one finished run for each day, also with two servers.
ALTER TABLE runs DROP CONSTRAINT runs_scheduled_for_key;
CREATE INDEX runs_by_scheduled_day ON runs (scheduled_for) WHERE scheduled_for IS NOT NULL;

-- The first and the last session that a request of a run brought for a security: the sessions
-- after the latest one stored before it (E04-REQ-60). None when it brought none.
ALTER TABLE run_results ADD COLUMN first_session date;
ALTER TABLE run_results ADD COLUMN last_session date;

-- The run that brought a rate.
ALTER TABLE exchange_rates ADD COLUMN run_id uuid REFERENCES runs (id);

-- What the rates phase of a run did for a currency: updated, or the code of its cause
-- (E04-REQ-55), with the sessions it brought. History: never changed.
CREATE TABLE rate_results (
    run_id        uuid NOT NULL REFERENCES runs (id),
    -- The currency whose rate to CHF was asked, such as EUR.
    currency      text NOT NULL,
    cause         text,
    first_session date,
    last_session  date,
    recorded_at   timestamptz NOT NULL
);
CREATE INDEX rate_results_by_run ON rate_results (run_id);
