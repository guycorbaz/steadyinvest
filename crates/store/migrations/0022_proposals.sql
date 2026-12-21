-- The candidate securities that agents propose, and the members' decisions (epic 7, story 4).
-- Both are history: records are added, never changed. A candidate holds no figure.

CREATE TABLE candidate_proposals (
    id           uuid PRIMARY KEY,
    -- The key that proposed it; a revoked key keeps its proposals.
    key_id       uuid NOT NULL REFERENCES agent_keys (id),
    -- In capitals, with its exchange suffix, such as ROG.SW.
    symbol       text NOT NULL,
    -- As the agent wrote them: untrusted text, shown as plain text only.
    company_name text NOT NULL,
    body         text NOT NULL,
    -- http and https addresses only, 1 to 10.
    links        text[] NOT NULL,
    proposed_at  timestamptz NOT NULL
);
CREATE INDEX candidate_proposals_by_key ON candidate_proposals (key_id, symbol);

-- One decision for each proposal: the first one stays.
CREATE TABLE proposal_decisions (
    proposal_id uuid PRIMARY KEY REFERENCES candidate_proposals (id),
    member_id   uuid NOT NULL REFERENCES members (id),
    kind        text NOT NULL CHECK (kind IN ('accepted', 'rejected')),
    decided_at  timestamptz NOT NULL
);
