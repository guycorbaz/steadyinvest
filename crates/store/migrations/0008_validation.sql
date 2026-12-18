-- A validation of a study (E03-REQ-98): a revision of kind `validation`, and the verdict of that
-- moment, its figures rounded to 6 decimal places (E03-REQ-99). The revision's author and time
-- are the validator and the date. History: records are added, never changed.
CREATE TABLE study_validations (
    revision_id uuid PRIMARY KEY REFERENCES study_revisions (id),
    verdict     jsonb NOT NULL
);
