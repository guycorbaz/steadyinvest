-- A member reviews the new data line by line (epic 4, story 7). History: records are added, never
-- changed.

-- The fact revision that a study revision applied or declined (E04-REQ-74, 75). The revision says
-- who and when; `replaced_fact_id` is the revision of the same figure that the study used before an
-- apply, none for a new year, so that the verdict stays on it until the review ends (E04-REQ-77).
-- A decision whose revision is undone no longer counts.
CREATE TABLE study_fact_decisions (
    revision_id      uuid PRIMARY KEY REFERENCES study_revisions (id),
    fact_id          uuid NOT NULL REFERENCES facts (id),
    decision         text NOT NULL CHECK (decision IN ('applied', 'declined')),
    replaced_fact_id uuid REFERENCES facts (id),
    CHECK (decision = 'applied' OR replaced_fact_id IS NULL)
);
