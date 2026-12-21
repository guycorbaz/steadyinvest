-- A member confirms a split (epic 4, story 8). A per-share figure that the provider restated to
-- another value than the exact rescale of the one a member accepted enters the study as that exact
-- rescale (provider 'split'): it names the revision it was computed from and the split. The
-- provider's value comes after it and waits beside the study (review of PR #335, INV-2).
ALTER TABLE facts ADD COLUMN rescaled_from uuid REFERENCES facts (id);
ALTER TABLE facts ADD COLUMN split_id uuid REFERENCES splits (id);
CREATE INDEX facts_by_rescaled_from ON facts (rescaled_from);
