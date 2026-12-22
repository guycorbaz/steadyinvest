-- Opening balances of the group's portfolio (epic 5, story 3): the holdings and the cash that a
-- group already has when it starts, typed once by hand, without inventing a deposit or a trade
-- (owner, Q7). Like every entry, they are only added, and corrected or cancelled by a reversal
-- (INV-4, AD-9); every value is an exact decimal (INV-5, AD-10).
--
-- An opening holding names its security, quote currency, bank account, date and quantity, and its
-- total cost in the quote currency and in CHF as the member types them; it moves no cash (no
-- `amount`). Opening cash is a deposit's twin: a bank account, a date, an amount and its
-- contributor, one entry per contributor (owner, 2026-12-22, E05-REQ-43).

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_kind_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_kind_check
    CHECK (kind IN ('deposit', 'withdrawal', 'transfer', 'buy', 'sell', 'opening_holding',
                    'opening_cash', 'reversal'));

-- The total cost of an opening holding, in its quote currency and in CHF, to the cent.
ALTER TABLE portfolio_entries ADD COLUMN cost numeric(20, 2) CHECK (cost > 0);
ALTER TABLE portfolio_entries ADD COLUMN cost_chf numeric(20, 2) CHECK (cost_chf > 0);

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
    -- No cash moves.
    WHEN 'opening_holding' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
    -- A deposit, a withdrawal and opening cash name their member.
    ELSE reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NOT NULL
END);

-- A trade names its price and fees; an opening holding its two costs, and no price, fees or rate
-- (its cost in CHF is typed, E05-REQ-42); no other entry names a security.
ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_trade_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_trade_check CHECK (
    CASE WHEN kind IN ('buy', 'sell') THEN
        security_id IS NOT NULL AND quote_currency IS NOT NULL AND quantity IS NOT NULL
        AND price IS NOT NULL AND fees IS NOT NULL AND cost IS NULL AND cost_chf IS NULL
        AND ((rate_chf IS NULL AND rate_typed IS NULL AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND rate_typed AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND NOT rate_typed AND rate_session IS NOT NULL))
    WHEN kind = 'opening_holding' THEN
        security_id IS NOT NULL AND quote_currency IS NOT NULL AND quantity IS NOT NULL
        AND cost IS NOT NULL AND cost_chf IS NOT NULL AND price IS NULL AND fees IS NULL
        AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
    ELSE security_id IS NULL AND quote_currency IS NULL AND quantity IS NULL AND price IS NULL
        AND fees IS NULL AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
        AND cost IS NULL AND cost_chf IS NULL
    END
);

-- The securities that the portfolio holds now: an opening holding adds its shares as a buy does.
CREATE OR REPLACE VIEW held_securities AS
    SELECT e.security_id
    FROM portfolio_entries e
    WHERE e.kind IN ('buy', 'sell', 'opening_holding')
      AND NOT EXISTS (SELECT FROM portfolio_entries r WHERE r.reverses = e.id)
    GROUP BY e.security_id
    HAVING sum(CASE e.kind WHEN 'sell' THEN -e.quantity ELSE e.quantity END) > 0;
