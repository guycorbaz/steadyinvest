-- The scheduled run (epic 4, story 3): the update time and the time zone of the installation.
-- History: the latest record applies; without one, scheduling is off and days are counted in
-- Europe/Zurich.
CREATE TABLE update_schedules (
    id          uuid PRIMARY KEY,
    -- None: scheduling is off.
    update_time time,
    -- A name of the IANA database, such as Europe/Zurich.
    time_zone   text NOT NULL,
    author_id   uuid NOT NULL REFERENCES members (id),
    saved_at    timestamptz NOT NULL
);

-- The day of the installation's zone that a scheduled run serves: one run for each day at most.
-- None for a run that a member started.
ALTER TABLE runs ADD COLUMN scheduled_for date UNIQUE;
