-- The split feed (epic 4, story 2). The table of `0010` is still empty: nothing wrote to it.
--
-- One row for each entry of the feed, under its date. Another ratio for the same date is a new
-- revision that takes the place of the one before. New and old shares are kept as the provider
-- states them: 1 for 3 has no exact decimal.
ALTER TABLE splits
    DROP COLUMN ratio,
    ADD COLUMN new_shares numeric NOT NULL CHECK (new_shares > 0),
    ADD COLUMN old_shares numeric NOT NULL CHECK (old_shares > 0),
    ADD COLUMN revision   integer NOT NULL CHECK (revision >= 1),
    -- In the first feed of the security, and dated before its first figure: it waits for nobody,
    -- and rebases prices.
    ADD COLUMN history    boolean NOT NULL,
    -- Who brought it: a run, or the fetch of a member.
    ADD COLUMN run_id     uuid REFERENCES runs (id),
    ADD COLUMN member_id  uuid REFERENCES members (id),
    ADD UNIQUE (security_id, split_date, revision);

-- The first split feed read for a security, an empty one too: only its entries can be history.
CREATE TABLE split_feeds (
    security_id uuid PRIMARY KEY REFERENCES securities (id),
    read_at     timestamptz NOT NULL
);

-- An entry that a feed no longer lists, or lists again. Without a row, it is listed. The row is on
-- the latest revision of its date and speaks for the date.
CREATE TABLE split_listings (
    id       uuid PRIMARY KEY,
    split_id uuid NOT NULL REFERENCES splits (id),
    listed   boolean NOT NULL,
    seen_at  timestamptz NOT NULL
);
CREATE INDEX ON split_listings (split_id);

-- What a member decided about an entry. It holds for its date and its ratio: the same entry in a
-- later revision does not wait again.
CREATE TABLE split_decisions (
    id         uuid PRIMARY KEY,
    split_id   uuid NOT NULL REFERENCES splits (id),
    kind       text NOT NULL CHECK (kind IN ('confirmed', 'rejected')),
    -- Whether the provider still listed the entry at that moment.
    listed     boolean NOT NULL,
    member_id  uuid NOT NULL REFERENCES members (id),
    decided_at timestamptz NOT NULL
);
CREATE INDEX ON split_decisions (split_id);
