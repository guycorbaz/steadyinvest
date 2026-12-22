-- Dividends, fees and other income of the group's portfolio (epic 5, story 5). Like every entry,
-- they are only added, and corrected or cancelled by a reversal (INV-4, AD-9); every value is an
-- exact decimal (INV-5, AD-10).
--
-- A dividend names its security, bank account and pay date, its gross amount and the tax withheld
-- in the dividend's currency as the bank's statement gives them (no rate is guessed, Q3), the
-- country that withheld it, an optional ex-dividend date, and its settled amount (`amount`) in the
-- bank account's currency, with the rate to CHF of the pay date for a bank account not in CHF, kept
-- as a trade keeps it (E05-REQ-63). A fee and other income name a bank account, a date, an amount
-- and what they are for; other income marked as a withholding refund names its country and,
-- optionally, the dividend it refunds (E05-REQ-64 to 66). None moves a holding (E05-REQ-62).

ALTER TABLE portfolio_entries DROP CONSTRAINT portfolio_entries_kind_check;
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_kind_check
    CHECK (kind IN ('deposit', 'withdrawal', 'transfer', 'buy', 'sell', 'opening_holding',
                    'opening_cash', 'dividend', 'fee', 'other_income', 'reversal'));

-- The currency of a dividend's gross and withheld amounts: the quote currency unless the statement
-- says another (ADRs, dual listings).
ALTER TABLE portfolio_entries ADD COLUMN dividend_currency text
    CHECK (dividend_currency ~ '^[A-Z]{3}$');
ALTER TABLE portfolio_entries ADD COLUMN gross numeric(20, 2) CHECK (gross > 0);
-- Zero allowed, never filled with a rate (E05-REQ-57).
ALTER TABLE portfolio_entries ADD COLUMN withheld numeric(20, 2) CHECK (withheld >= 0);
-- ISO 3166 alpha-2: the country that withheld the tax, or that a refund comes from.
ALTER TABLE portfolio_entries ADD COLUMN tax_country text CHECK (tax_country ~ '^[A-Z]{2}$');
ALTER TABLE portfolio_entries ADD COLUMN ex_date date;
-- What a fee or other income is for, as the member writes it.
ALTER TABLE portfolio_entries ADD COLUMN description text
    CHECK (char_length(description) BETWEEN 1 AND 200);
-- Other income: a withholding refund, and the dividend it refunds, if the member names one.
ALTER TABLE portfolio_entries ADD COLUMN refund boolean;
ALTER TABLE portfolio_entries ADD COLUMN refunds uuid REFERENCES portfolio_entries (id);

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
    -- A buy, a sell, a dividend, a fee and other income: one bank account, its amount, no member.
    ELSE reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
        AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
        AND to_amount IS NULL AND member_id IS NULL
END);

-- A dividend names its security and keeps the rate to CHF of its pay date as a trade keeps that of
-- its trade date; it names no quantity, price, fees or cost (E05-REQ-62).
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
    ELSE security_id IS NULL AND quote_currency IS NULL AND quantity IS NULL AND price IS NULL
        AND fees IS NULL AND rate_chf IS NULL AND rate_session IS NULL AND rate_typed IS NULL
        AND cost IS NULL AND cost_chf IS NULL
    END
);

-- What each kind of income or fee names, and nothing more.
ALTER TABLE portfolio_entries ADD CONSTRAINT portfolio_entries_income_check CHECK (
    CASE kind
    WHEN 'dividend' THEN
        dividend_currency IS NOT NULL AND gross IS NOT NULL AND withheld IS NOT NULL
        AND withheld <= gross AND tax_country IS NOT NULL
        AND (ex_date IS NULL OR ex_date <= entry_date)
        AND description IS NULL AND refund IS NULL AND refunds IS NULL
    WHEN 'fee' THEN
        description IS NOT NULL AND dividend_currency IS NULL AND gross IS NULL
        AND withheld IS NULL AND tax_country IS NULL AND ex_date IS NULL AND refund IS NULL
        AND refunds IS NULL
    WHEN 'other_income' THEN
        description IS NOT NULL AND dividend_currency IS NULL AND gross IS NULL
        AND withheld IS NULL AND ex_date IS NULL AND refund IS NOT NULL
        AND (CASE WHEN refund THEN tax_country IS NOT NULL
                  ELSE tax_country IS NULL AND refunds IS NULL END)
    ELSE dividend_currency IS NULL AND gross IS NULL AND withheld IS NULL AND tax_country IS NULL
        AND ex_date IS NULL AND description IS NULL AND refund IS NULL AND refunds IS NULL
    END
);
