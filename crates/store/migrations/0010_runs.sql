-- Updates from the data provider: the runs, the calls they cost and the daily budget (epic 4,
-- story 1). Every table is history: records are added, never changed. `rights.rs` lists those that
-- the role of the job may write.

-- A run starts here and ends in `run_ends`. One without an end, while none is going, was cut with
-- its server.
CREATE TABLE runs (
    id         uuid PRIMARY KEY,
    -- `manual`: an administrator chose "Update now".
    kind       text NOT NULL,
    -- None for a run that nobody asked for.
    member_id  uuid REFERENCES members (id),
    started_at timestamptz NOT NULL
);
CREATE INDEX runs_by_start ON runs (started_at DESC);

-- What a phase of a run did for a security: updated, or the cause (a code) why not.
CREATE TABLE run_results (
    run_id      uuid NOT NULL REFERENCES runs (id),
    phase       text NOT NULL,
    security_id uuid NOT NULL REFERENCES securities (id),
    cause       text,
    recorded_at timestamptz NOT NULL,
    PRIMARY KEY (run_id, phase, security_id)
);

CREATE TABLE run_ends (
    run_id   uuid PRIMARY KEY REFERENCES runs (id),
    ended_at timestamptz NOT NULL,
    -- Why it stopped before its last security (a code); none when it did all its work.
    stop     text
);

-- One row for each request, written before it leaves, so that a failed one counts and a restart
-- forgets none. `day`: the provider's day, in universal time. `calls`: what EODHD bills.
CREATE TABLE provider_calls (
    id      uuid PRIMARY KEY,
    day     date NOT NULL,
    calls   integer NOT NULL CHECK (calls >= 1),
    -- None for the fetch of a member.
    run_id  uuid REFERENCES runs (id),
    sent_at timestamptz NOT NULL
);
CREATE INDEX provider_calls_by_day ON provider_calls (day);
CREATE INDEX provider_calls_by_run ON provider_calls (run_id);

-- The days on which the provider said that the limit of the account is reached.
CREATE TABLE provider_stops (
    day     date PRIMARY KEY,
    seen_at timestamptz NOT NULL
);

-- The daily budget, in calls. The latest record applies; without one, the default of the server.
CREATE TABLE provider_budgets (
    id          uuid PRIMARY KEY,
    daily_calls integer NOT NULL CHECK (daily_calls >= 1),
    author_id   uuid NOT NULL REFERENCES members (id),
    saved_at    timestamptz NOT NULL
);

-- The run that brought a fact; none for a member's fetch or a typed figure.
ALTER TABLE facts ADD COLUMN run_id uuid REFERENCES runs (id);

-- The places of the next stories, which may still change them while they are empty. They exist
-- already so that the rights of the job name them (E04-REQ-16).
CREATE TABLE splits (
    id            uuid PRIMARY KEY,
    security_id   uuid NOT NULL REFERENCES securities (id),
    split_date    date NOT NULL,
    -- New shares for one old share: 2 for a 2:1 split.
    ratio         numeric NOT NULL CHECK (ratio > 0),
    provider      text NOT NULL,
    first_seen_at timestamptz NOT NULL
);
CREATE TABLE exchange_rates (
    id             uuid PRIMARY KEY,
    base_currency  text NOT NULL,
    quote_currency text NOT NULL,
    session_date   date NOT NULL,
    revision       integer NOT NULL CHECK (revision >= 1),
    rate           numeric NOT NULL CHECK (rate > 0),
    provider       text NOT NULL,
    first_seen_at  timestamptz NOT NULL,
    UNIQUE (base_currency, quote_currency, session_date, revision)
);
