-- The judgment values that agents propose for a study, and the members' decisions (epic 7, story 5).
-- Both are history: records are added, never changed. A proposal changes no study: only a member's
-- acceptance under the lock adds a revision, named by its decision (INV-1, INV-3).

CREATE TABLE judgment_proposals (
    id            uuid PRIMARY KEY,
    -- The key that proposed it; a revoked key keeps its proposals.
    key_id        uuid NOT NULL REFERENCES agent_keys (id),
    study_id      uuid NOT NULL REFERENCES studies (id),
    -- One of the eight numeric judgments of a study.
    field         text NOT NULL CHECK (field IN (
                      'judged_avg_high_pe', 'judged_avg_low_pe', 'estimated_high_eps',
                      'estimated_low_eps', 'projected_sales_growth_pct',
                      'projected_eps_growth_pct', 'recent_severe_low',
                      'present_full_year_dividend')),
    -- Checked by the rules of the study page for that judgment.
    value         numeric NOT NULL,
    -- The currency of a per-share judgment; none for a P/E or a growth.
    currency      text,
    -- The revision of the study that the agent read, and the value of the judgment in it.
    study_version integer NOT NULL CHECK (study_version >= 1),
    value_then    numeric,
    -- As the agent wrote them: untrusted text, shown as plain text only.
    body          text NOT NULL,
    -- http and https addresses only, 0 to 10.
    links         text[] NOT NULL,
    proposed_at   timestamptz NOT NULL
);
CREATE INDEX judgment_proposals_by_key ON judgment_proposals (key_id, study_id, field);
CREATE INDEX judgment_proposals_by_study ON judgment_proposals (study_id);

-- One decision for each proposal: the first one stays. An acceptance names the revision that holds
-- the value, unless the value was in use already and no revision was added.
CREATE TABLE judgment_decisions (
    proposal_id uuid PRIMARY KEY REFERENCES judgment_proposals (id),
    member_id   uuid NOT NULL REFERENCES members (id),
    kind        text NOT NULL CHECK (kind IN ('accepted', 'rejected')),
    decided_at  timestamptz NOT NULL,
    revision_id uuid UNIQUE REFERENCES study_revisions (id),
    CHECK (kind = 'accepted' OR revision_id IS NULL)
);
