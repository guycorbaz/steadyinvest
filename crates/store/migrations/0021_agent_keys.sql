-- The keys of the agents and the log of their requests (epic 7, story 1).
-- Keys and revocations are history: records are added, never changed. The log is a log: the server
-- keeps the latest lines of each key and removes the older ones (see `rights.rs`).

CREATE TABLE agent_keys (
    -- Part of the key itself, so that one row is compared with the value that arrives.
    id         uuid PRIMARY KEY,
    name       text NOT NULL,
    -- The name in lower case. The name of a revoked key stays taken: past lines name one agent.
    name_key   text NOT NULL UNIQUE,
    -- SHA-256 of the whole key: a copy of the database opens nothing (E07-REQ-03).
    key_hash   bytea NOT NULL CHECK (octet_length(key_hash) = 32),
    member_id  uuid NOT NULL REFERENCES members (id),
    author_id  uuid NOT NULL REFERENCES members (id),
    created_at timestamptz NOT NULL
);

CREATE TABLE agent_key_revocations (
    key_id     uuid PRIMARY KEY REFERENCES agent_keys (id),
    author_id  uuid NOT NULL REFERENCES members (id),
    revoked_at timestamptz NOT NULL
);

CREATE TABLE agent_requests (
    id           uuid PRIMARY KEY,
    -- None: the request carried no key, or one that this installation does not know.
    key_id       uuid REFERENCES agent_keys (id),
    -- The name of the function; none for an address that is no function. Never the address itself.
    function     text,
    requested_at timestamptz NOT NULL,
    status       integer NOT NULL,
    -- The code of the refusal; none when the request was served.
    refusal      text
);
CREATE INDEX agent_requests_by_key ON agent_requests (key_id, requested_at DESC, id DESC);
