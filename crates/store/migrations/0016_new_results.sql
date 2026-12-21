-- New results beside the confirmed study (epic 4, story 6). Every table is history: records are
-- added, never changed.

-- How often the runs fetch the statements of a security: once a week by default, at every run
-- when an administrator chooses daily (E04-REQ-61, 62). The latest record applies.
CREATE TABLE statement_frequencies (
    id        uuid PRIMARY KEY,
    daily     boolean NOT NULL,
    author_id uuid NOT NULL REFERENCES members (id),
    saved_at  timestamptz NOT NULL
);

-- Each interim period of a security with its measured length and its check (AD-4, E04-REQ-64):
-- `confirmed` (its year adds up), `same_rhythm` (as the last confirmed year), or the reason it is
-- to check. A period is named by its first and last day; a changed value or check adds a revision.
CREATE TABLE interim_periods (
    id            uuid PRIMARY KEY,
    security_id   uuid NOT NULL REFERENCES securities (id),
    period_start  date NOT NULL,
    period_end    date NOT NULL,
    revision      integer NOT NULL CHECK (revision >= 1),
    months        integer NOT NULL CHECK (months >= 0),
    sales         numeric NOT NULL,
    net_profit    numeric NOT NULL,
    shares        numeric,
    -- None when the statements state none.
    currency      text,
    measure       text NOT NULL CHECK (measure IN ('confirmed', 'same_rhythm', 'does_not_add_up',
                    'unknown_rhythm', 'other_currency', 'looks_cumulative')),
    provider      text NOT NULL,
    first_seen_at timestamptz NOT NULL,
    run_id        uuid REFERENCES runs (id),
    UNIQUE (security_id, period_start, period_end, revision)
);

-- The latest statements fetch of a security is read at each statements phase.
CREATE INDEX run_results_by_phase ON run_results (security_id, phase, recorded_at DESC);
