-- The result of each backup. The files themselves are in the backup folder.
CREATE TABLE backup_runs (
    id     uuid PRIMARY KEY,
    kind   text NOT NULL,
    run_at timestamptz NOT NULL,
    -- The name of the file, or why there is none.
    file   text,
    reason text,
    CHECK ((file IS NULL) <> (reason IS NULL))
);
