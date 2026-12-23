-- The migration of the validations to the current method (E01-REQ-36 to 45, owner decision Q-C of
-- 2026-12-23: « on migre les études afin que toutes soient cohérentes »). The application reads a
-- validation made under an earlier method again under the current one, once, at its start, and adds
-- the verdict it gives here: the validation itself is not changed (INV-4), and stays in the
-- history. History: records are added, never changed.
CREATE TABLE validation_migrations (
    id             uuid PRIMARY KEY,
    -- The validation read again. Removed with it, when a whole study is deleted (E03-REQ-205).
    revision_id    uuid NOT NULL REFERENCES study_validations (revision_id) ON DELETE CASCADE,
    -- The method it was read under (`ssg-1.8.0`): once per validation and method.
    method_version text NOT NULL,
    -- The verdict under that method, on the shares of the validation, figures rounded to 6
    -- decimals, as a validation keeps it. NULL when the reading was skipped.
    verdict        jsonb,
    -- The forecast range (the forecast high and low and the zone bounds) moved: the study is to
    -- review until a member confirms it (E01-REQ-40). False when skipped.
    range_moved    boolean NOT NULL,
    -- Why the validation could not be read under that method (`no_full_verdict`, `unreadable`):
    -- an attempt, recorded once, so that no later start tries it again nor writes a backup for it;
    -- the kept verdict stays in force (E01-REQ-42).
    skipped        text CHECK (skipped IN ('no_full_verdict', 'unreadable')),
    migrated_at    timestamptz NOT NULL,
    UNIQUE (revision_id, method_version),
    CHECK ((verdict IS NULL) = (skipped IS NOT NULL) AND (skipped IS NULL OR NOT range_moved))
);

-- A member confirms a migration that moved the range (E01-REQ-41). History as well.
CREATE TABLE validation_migration_confirmations (
    migration_id uuid PRIMARY KEY REFERENCES validation_migrations (id) ON DELETE CASCADE,
    member_id    uuid NOT NULL REFERENCES members (id),
    confirmed_at timestamptz NOT NULL
);
