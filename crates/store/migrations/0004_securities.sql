-- Securities fetched from a provider, their facts and the watchlist. Every table is history:
-- records are added, never changed. The provider key is not here.

CREATE TABLE securities (
    id         uuid PRIMARY KEY,
    -- The provider symbol with its exchange suffix, such as NESN.SW.
    symbol     text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL
);

-- What the provider says of the company. The latest record applies.
CREATE TABLE security_profiles (
    id                 uuid PRIMARY KEY,
    security_id        uuid NOT NULL REFERENCES securities (id),
    name               text,
    exchange           text,
    quote_currency     text NOT NULL,
    -- None when the provider serves no statement.
    statement_currency text,
    provider           text NOT NULL,
    seen_at            timestamptz NOT NULL
);
CREATE INDEX security_profiles_by_security ON security_profiles (security_id, seen_at DESC);

-- Each fact with its description (AD-3). A changed value adds a revision; the earlier one stays.
-- `period`: the fiscal year (2024) for a yearly figure, the session date (2026-12-17) for a
-- price, `start/end` for the earnings per share of the last twelve months.
CREATE TABLE facts (
    id            uuid PRIMARY KEY,
    security_id   uuid NOT NULL REFERENCES securities (id),
    kind          text NOT NULL,
    period        text NOT NULL,
    revision      integer NOT NULL CHECK (revision >= 1),
    value         numeric NOT NULL,
    currency      text NOT NULL,
    provider      text NOT NULL,
    first_seen_at timestamptz NOT NULL,
    UNIQUE (security_id, kind, period, revision)
);

-- Who added a security to the watchlist or removed it there. The latest record applies.
CREATE TABLE watchlist_events (
    id          uuid PRIMARY KEY,
    security_id uuid NOT NULL REFERENCES securities (id),
    member_id   uuid NOT NULL REFERENCES members (id),
    kind        text NOT NULL CHECK (kind IN ('follow', 'remove')),
    happened_at timestamptz NOT NULL
);
CREATE INDEX watchlist_events_by_security ON watchlist_events (security_id, happened_at DESC);
