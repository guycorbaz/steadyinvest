-- Buys and sells of the group's portfolio (epic 5, story 2). A trade is an entry like the others:
-- added, never changed, corrected or cancelled by a reversal (INV-4, AD-9). Its settled amount is
-- the column `amount`, in the currency of its bank account; every value is an exact decimal
-- (INV-5, AD-10).

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_kind_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_kind_check
    CHECK (kind IN ('deposit', 'withdrawal', 'transfer', 'buy', 'sell', 'reversal'));

-- The security traded, with its quote currency when the trade was recorded (its main currency:
-- a price in hundredths is kept in pounds, AD-11 and the owner's « vraies valeurs »).
ALTER TABLE portfolio_entries ADD COLUMN security_id uuid REFERENCES securities (id);
ALTER TABLE portfolio_entries ADD COLUMN quote_currency text CHECK (quote_currency ~ '^[A-Z]{3}$');
-- At most 6 decimals: funds and ETFs trade fractions (E05-REQ-29).
ALTER TABLE portfolio_entries ADD COLUMN quantity numeric(24, 6) CHECK (quantity > 0);
-- In the quote currency, with the decimals given.
ALTER TABLE portfolio_entries ADD COLUMN price numeric CHECK (price > 0);
-- One amount for brokerage, stamp duty and exchange fees, in the bank account's currency (Q2).
ALTER TABLE portfolio_entries ADD COLUMN fees numeric(20, 2) CHECK (fees >= 0);
-- The rate to CHF of the bank account's currency on the trade date, kept with the entry so that
-- the cost in CHF keeps it (E05-REQ-34 to 37): none for a bank account in CHF. A stored rate
-- names its session; a typed one is marked (Q8).
ALTER TABLE portfolio_entries ADD COLUMN rate_chf numeric CHECK (rate_chf > 0);
ALTER TABLE portfolio_entries ADD COLUMN rate_session date;
ALTER TABLE portfolio_entries ADD COLUMN rate_typed boolean;

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_check CHECK (CASE kind
    WHEN 'reversal' THEN reverses IS NOT NULL AND reason IS NOT NULL AND entry_date IS NULL
        AND bank_account_id IS NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL AND replaces IS NULL
    WHEN 'transfer' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL
        AND to_bank_account_id IS NOT NULL AND to_amount IS NOT NULL AND member_id IS NULL
        AND to_bank_account_id <> bank_account_id
    WHEN 'buy' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
    WHEN 'sell' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
    ELSE reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NOT NULL
END);

-- A trade names its security, quantity, price and fees; no other entry does. Its rate is stored
-- (with its session) or typed (without), or absent, the three together.
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_trade_check CHECK (
    CASE WHEN kind IN ('buy', 'sell') THEN
        security_id IS NOT NULL AND quote_currency IS NOT NULL AND quantity IS NOT NULL
        AND price IS NOT NULL AND fees IS NOT NULL
        AND ((rate_chf IS NULL AND rate_typed IS NULL AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND rate_typed AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND NOT rate_typed AND rate_session IS NOT NULL))
    ELSE security_id IS NULL AND quote_currency IS NULL AND quantity IS NULL AND price IS NULL
        AND fees IS NULL AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
    END
);
CREATE INDEX portfolio_entries_by_security ON portfolio_entries (security_id)
    WHERE security_id IS NOT NULL;

-- The securities that the portfolio holds now: a trade that no reversal took back, summed over the
-- bank accounts (no account goes below zero, E05-REQ-32). The job reads this view and no entry: it
-- learns which securities to update (E05-REQ-40, 91, 92), not what they cost.
CREATE VIEW held_securities AS
    SELECT e.security_id
    FROM portfolio_entries e
    WHERE e.kind IN ('buy', 'sell')
      AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = e.id)
    GROUP BY e.security_id
    HAVING sum(CASE e.kind WHEN 'buy' THEN e.quantity ELSE -e.quantity END) > 0;
