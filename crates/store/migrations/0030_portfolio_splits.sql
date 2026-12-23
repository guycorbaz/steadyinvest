-- A confirmed split moves the holdings to the new shares (epic 5, story 7). The holdings are read
-- through the splits in use, history or confirmed, on reading (E05-REQ-78, 84): an entry dated
-- before a split counts its quantity times the ratio, its cost unchanged. Nothing of an entry is
-- changed (INV-4); the closes stay as traded (AD-11).
--
-- What a confirmation did to the holdings is recorded with the decision, in its transaction
-- (E05-REQ-79): for each bank account that held the security on the eve of the split, the quantity
-- and the average cost per share before and after, and the cost in CHF, which a split leaves
-- unchanged. The decision gives the member and the moment.
CREATE TABLE portfolio_split_rescales (
    id               uuid PRIMARY KEY,
    decision_id      uuid NOT NULL REFERENCES split_decisions (id),
    bank_account_id  uuid NOT NULL REFERENCES bank_accounts (id),
    security_id      uuid NOT NULL REFERENCES securities (id),
    quote_currency   text NOT NULL CHECK (quote_currency ~ '^[A-Z]{3}$'),
    -- Of the shares held on the eve of the split, on the shares of the moment of the decision,
    -- before it and after it.
    quantity_before  numeric NOT NULL CHECK (quantity_before > 0),
    quantity_after   numeric NOT NULL CHECK (quantity_after > 0),
    -- Per share, in the quote currency, fees included; exact (no rounding).
    average_before   numeric NOT NULL CHECK (average_before >= 0),
    average_after    numeric NOT NULL CHECK (average_after >= 0),
    cost_chf         numeric NOT NULL CHECK (cost_chf >= 0),
    UNIQUE (decision_id, bank_account_id, security_id, quote_currency)
);

-- Whether the portfolio holds a security, each time it changes: a split read into the holdings
-- may hold shares that the entries as recorded do not sum to (buy 10, split 2:1, sell 15 holds 5).
-- Written under the lock of the portfolio by the change that moves it, an entry or a confirmed
-- split; only added. The latest is the one of the highest id, a UUIDv7 made under the lock.
CREATE TABLE portfolio_held (
    id          uuid PRIMARY KEY,
    security_id uuid NOT NULL REFERENCES securities (id),
    held        boolean NOT NULL,
    recorded_at timestamptz NOT NULL
);
CREATE INDEX ON portfolio_held (security_id, id);

-- Before this story no split moved a holding: the entries as recorded give what is held.
INSERT INTO portfolio_held (id, security_id, held, recorded_at)
    SELECT uuidv7(), security_id, true, now() FROM held_securities;

-- The securities that the portfolio holds now: the latest record of each says so.
CREATE OR REPLACE VIEW held_securities AS
    SELECT h.security_id
    FROM (SELECT DISTINCT ON (security_id) security_id, held FROM portfolio_held
          ORDER BY security_id, id DESC) h
    WHERE h.held;
