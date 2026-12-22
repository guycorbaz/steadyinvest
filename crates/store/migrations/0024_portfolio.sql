-- The group's one portfolio (epic 5, story 1): bank accounts, each in one currency, and the entries
-- of their cash. Every table is history: records are added, never changed (INV-4, AD-9). A
-- correction or a cancellation adds a reversal that names the entry it reverses; amounts are exact
-- decimals (INV-5, AD-10).

CREATE TABLE bank_accounts (
    id         uuid PRIMARY KEY,
    -- Three capital letters, such as CHF. It never changes: a bank's account in another currency is
    -- another bank account (owner, Q1).
    currency   text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    created_by uuid NOT NULL REFERENCES members (id),
    created_at timestamptz NOT NULL
);

-- The names of a bank account, the first one included: the latest one is in use, the earlier ones
-- stay with their authors (E05-REQ-05). No two bank accounts use one name at once; the server
-- checks it under the lock of the portfolio, since earlier names stay here.
CREATE TABLE bank_account_names (
    id              uuid PRIMARY KEY,
    bank_account_id uuid NOT NULL REFERENCES bank_accounts (id),
    name            text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
    -- In lower case: "UBS CHF" and "ubs chf" are one name.
    name_key        text NOT NULL,
    named_by        uuid NOT NULL REFERENCES members (id),
    named_at        timestamptz NOT NULL
);
CREATE INDEX bank_account_names_by_account ON bank_account_names (bank_account_id, named_at);

-- Each entry of the portfolio. A reversal names the entry it corrects or cancels and carries the
-- reason; a correction's replacement names the entry it replaces. Later stories add the kinds and
-- the columns of trades, dividends and opening balances.
CREATE TABLE portfolio_entries (
    id                 uuid PRIMARY KEY,
    -- 1, 2, 3… in the order of recording, under the lock of the portfolio: how the page names it.
    number             integer NOT NULL UNIQUE CHECK (number >= 1),
    kind               text NOT NULL CHECK (kind IN ('deposit', 'withdrawal', 'transfer', 'reversal')),
    -- The day of the money movement, in the installation's time zone.
    entry_date         date,
    -- The bank account of a deposit or a withdrawal, or the one that a transfer leaves, with the
    -- amount in its currency.
    bank_account_id    uuid REFERENCES bank_accounts (id),
    amount             numeric(20, 2) CHECK (amount > 0),
    -- The bank account that a transfer reaches, and the amount arriving in its currency.
    to_bank_account_id uuid REFERENCES bank_accounts (id),
    to_amount          numeric(20, 2) CHECK (to_amount > 0),
    -- The contributor of a deposit, the member a withdrawal is paid to: an account, open or closed
    -- (owner, Q5).
    member_id          uuid REFERENCES members (id),
    -- A reversal: the entry it corrects or cancels. Once only (E05-REQ-20).
    reverses           uuid UNIQUE REFERENCES portfolio_entries (id),
    -- A replacement: the entry that its correction reversed.
    replaces           uuid UNIQUE REFERENCES portfolio_entries (id),
    reason             text CHECK (char_length(reason) BETWEEN 1 AND 500),
    author_id          uuid NOT NULL REFERENCES members (id),
    recorded_at        timestamptz NOT NULL,
    CHECK (CASE kind
        WHEN 'reversal' THEN reverses IS NOT NULL AND reason IS NOT NULL AND entry_date IS NULL
            AND bank_account_id IS NULL AND amount IS NULL AND to_bank_account_id IS NULL
            AND to_amount IS NULL AND member_id IS NULL AND replaces IS NULL
        WHEN 'transfer' THEN reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
            AND bank_account_id IS NOT NULL AND amount IS NOT NULL
            AND to_bank_account_id IS NOT NULL AND to_amount IS NOT NULL AND member_id IS NULL
            AND to_bank_account_id <> bank_account_id
        ELSE reverses IS NULL AND reason IS NULL AND entry_date IS NOT NULL
            AND bank_account_id IS NOT NULL AND amount IS NOT NULL AND to_bank_account_id IS NULL
            AND to_amount IS NULL AND member_id IS NOT NULL
    END)
);

-- The command key that the page sends with each change (Consistency conventions, "Repeated
-- commands"): a request that arrives twice is recorded once, and the second gets the first answer
-- (E05-REQ-22).
CREATE TABLE portfolio_commands (
    key             uuid PRIMARY KEY,
    member_id       uuid NOT NULL REFERENCES members (id),
    command         text NOT NULL,
    -- What the first request recorded: the numbers of its entries, or its bank account.
    entry_numbers   integer[] NOT NULL,
    bank_account_id uuid REFERENCES bank_accounts (id),
    done_at         timestamptz NOT NULL
);
