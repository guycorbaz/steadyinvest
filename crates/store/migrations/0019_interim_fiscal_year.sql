-- A study flags the figures of a fiscal year whose interim periods do not add up (story 3.10,
-- E03-REQ-129): each period names the published fiscal year whose closing covers it, so that a
-- year ending in June holds the quarters of the autumn before. NULL after the last published year.
ALTER TABLE interim_periods ADD COLUMN fiscal_year integer;
CREATE INDEX interim_periods_by_fiscal_year ON interim_periods (security_id, fiscal_year);
