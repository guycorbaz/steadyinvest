-- The pause of a run between two EODHD requests, in seconds (epic 4, story 3; lead at the owner's
-- request, 2026-12-20). The latest record applies; without one, the default of the server. A
-- member's fetch keeps the pause of the line.
CREATE TABLE provider_run_pauses (
    id        uuid PRIMARY KEY,
    seconds   integer NOT NULL CHECK (seconds BETWEEN 1 AND 60),
    author_id uuid NOT NULL REFERENCES members (id),
    saved_at  timestamptz NOT NULL
);
