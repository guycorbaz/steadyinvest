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
    -- Dated before the first fetch of the security: it waits for nobody, and rebases prices.
    ADD COLUMN history    boolean NOT NULL,
    -- Who brought it: a run, or the fetch of a member.
    ADD COLUMN run_id     uuid REFERENCES runs (id),
    ADD COLUMN member_id  uuid REFERENCES members (id),
    ADD UNIQUE (security_id, split_date, revision);

-- What a member decided about an entry. It holds for its date and its ratio: the same entry in a
-- later revision does not wait again. An entry that is not history and has no decision waits.
CREATE TABLE split_decisions (
    split_id   uuid PRIMARY KEY REFERENCES splits (id),
    kind       text NOT NULL CHECK (kind IN ('confirmed', 'rejected')),
    member_id  uuid NOT NULL REFERENCES members (id),
    decided_at timestamptz NOT NULL
);
