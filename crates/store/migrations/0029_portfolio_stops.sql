-- Trailing stops of the group's portfolio (epic 5, story 6): the club's own rule, not part of the
-- NAIC method (INV-7). A stop is a percentage below the highest close since it was set; its level
-- is computed on reading from the stored closes (E05-REQ-69, 70), never stored.
--
-- Each setting, change and removal is an entry of the portfolio, only added, with its date, its
-- security and its author (E05-REQ-67, 71, 72, 77; INV-4). `stop` sets the percentage, or changes
-- it while a stop stands; `stop_removal` removes it. Neither names a bank account or moves cash,
-- and neither is corrected or cancelled: a stop is changed or removed by a new entry. A `stop`
-- records whether it set a stop or changed the one that stood, as the member saw it then: a
-- setting always starts from its own day (lead decision 2026-12-23).

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_kind_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_kind_check
    CHECK (kind IN ('deposit', 'withdrawal', 'transfer', 'buy', 'sell', 'opening_holding',
                    'opening_cash', 'dividend', 'fee', 'other_income', 'stop', 'stop_removal',
                    'reversal'));

-- Above 0 and below 100, 2 decimals at most (E05-REQ-68).
ALTER TABLE portfolio_entries ADD COLUMN stop_percentage numeric(5, 2)
    CHECK (stop_percentage > 0 AND stop_percentage < 100);
ALTER TABLE portfolio_entries ADD COLUMN stop_change boolean;

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_check CHECK (CASE kind
    WHEN 'reversal' THEN reverses IS NOT NULL AND reason IS NOT NULL AND entry_date IS NULL
        AND bank_account_id IS NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL AND replaces IS NULL
    WHEN 'transfer' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL
        AND to_bank_account_id IS NOT NULL AND to_amount IS NOT NULL AND member_id IS NULL
        AND to_bank_account_id <> bank_account_id
    -- No cash moves.
    WHEN 'opening_holding' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
    -- A deposit, a withdrawal and opening cash name their member.
    WHEN 'deposit' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NOT NULL
    WHEN 'withdrawal' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NOT NULL
    WHEN 'opening_cash' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NOT NULL
    -- A stop names no bank account, no amount and no member; it is never replaced.
    WHEN 'stop' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL AND replaces IS NULL
    WHEN 'stop_removal' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NULL AND amount IS NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL AND replaces IS NULL
    -- A buy, a sell, a dividend, a fee and other income: one bank account, its amount, no member.
    ELSE reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
END);

-- A stop and its removal name their security, and a stop its percentage; nothing of a trade.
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
    WHEN kind = 'dividend' THEN
        security_id IS NOT NULL AND quote_currency IS NULL AND quantity IS NULL
        AND price IS NULL AND fees IS NULL AND cost IS NULL AND cost_chf IS NULL
        AND ((rate_chf IS NULL AND rate_typed IS NULL AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND rate_typed AND rate_session IS NULL)
          OR (rate_chf IS NOT NULL AND NOT rate_typed AND rate_session IS NOT NULL))
    WHEN kind IN ('stop', 'stop_removal') THEN
        security_id IS NOT NULL AND quote_currency IS NULL AND quantity IS NULL
        AND price IS NULL AND fees IS NULL AND cost IS NULL AND cost_chf IS NULL
        AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
    ELSE security_id IS NULL AND quote_currency IS NULL AND quantity IS NULL AND price IS NULL
        AND fees IS NULL AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
        AND cost IS NULL AND cost_chf IS NULL
    END
);

ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_stop_check CHECK (
    CASE kind
    WHEN 'stop' THEN stop_percentage IS NOT NULL AND stop_change IS NOT NULL
    ELSE stop_percentage IS NULL AND stop_change IS NULL
    END
);
