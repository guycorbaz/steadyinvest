-- Accounts, sessions and the history of accounts.
-- The server grants rights on these tables at each start: see `rights.rs`.

CREATE TABLE members (
    id            uuid PRIMARY KEY,
    name          text NOT NULL,
    -- The name in lower case: "Anna" and "anna" are one account.
    name_key      text NOT NULL UNIQUE,
    password_hash text NOT NULL,
    access_level  text NOT NULL CHECK (access_level IN ('read_only', 'studies', 'administrator')),
    language      text NOT NULL CHECK (language IN ('en', 'fr')),
    created_at    timestamptz NOT NULL
);

CREATE TABLE sessions (
    -- SHA-256 of the token: a copy of the database opens no session.
    token_hash   bytea PRIMARY KEY,
    member_id    uuid NOT NULL REFERENCES members (id),
    created_at   timestamptz NOT NULL,
    last_used_at timestamptz NOT NULL
);

CREATE TABLE sign_in_failures (
    id        uuid PRIMARY KEY,
    name_key  text NOT NULL,
    failed_at timestamptz NOT NULL
);
CREATE INDEX sign_in_failures_by_name ON sign_in_failures (name_key, failed_at DESC);
CREATE INDEX sign_in_failures_by_age ON sign_in_failures (failed_at);

-- History: who did what to which account. Records are added, never changed.
CREATE TABLE account_events (
    id          uuid PRIMARY KEY,
    member_id   uuid NOT NULL REFERENCES members (id),
    author_id   uuid NOT NULL REFERENCES members (id),
    kind        text NOT NULL,
    happened_at timestamptz NOT NULL
);
