-- The complete deletion of a study (E03-REQ-205 to 216, owner decisions of 2026-12-23). The
-- application role keeps no DELETE right on the tables of a study: it removes a whole study
-- through the one function below, which writes the line of the log in the same step. That is
-- narrower than DELETE rights on those tables, which would let it remove one revision or one note
-- and rewrite history. The server grants the function to the application role at each start, and
-- to no other role (`rights.rs`).

-- The log of the deletions (E03-REQ-211): the symbol, the member, the moment and the reason, and
-- nothing of the study. History: records are added, never changed; only the function adds them.
CREATE TABLE study_deletions (
    id          uuid PRIMARY KEY,
    security_id uuid NOT NULL REFERENCES securities (id),
    -- As it was at the deletion: the log reads without the security.
    symbol      text NOT NULL,
    member_id   uuid NOT NULL REFERENCES members (id),
    deleted_at  timestamptz NOT NULL,
    reason      text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 500)
);
CREATE INDEX study_deletions_by_moment ON study_deletions (deleted_at DESC, id DESC);

-- Remove one study and everything that names it, children first, and add the line of the log.
-- The server calls it after its checks (who may, the edit hand, a held security), under the lock
-- of the portfolio and then that of the security; the function makes the same three checks again,
-- so that the application role alone cannot delete a study that the rules keep (E03-REQ-206 to
-- 208). Each refusal has its own SQLSTATE, which the server reads: SD001 the member may not,
-- SD002 another member holds the edit hand (their name in DETAIL), SD003 the portfolio holds the
-- security. `false`: no such study, nothing done.
CREATE FUNCTION delete_study(
    p_study uuid, p_line uuid, p_member uuid, p_reason text, p_at timestamptz
) RETURNS boolean
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    v_security   uuid;
    v_symbol     text;
    v_created_by uuid;
    v_level      text;
    v_holder     uuid;
    v_holder_of  text;
BEGIN
    -- The application role alone, whatever a restore without privileges left open until the next
    -- start of the server gives the rights again (`rights.rs`). The cast to `name` cuts the text
    -- to 63 bytes, as PostgreSQL cut the name of the role when the server created it.
    IF session_user <> (current_database() || '_app')::name THEN
        RAISE EXCEPTION 'only the application deletes a study' USING ERRCODE = '42501';
    END IF;
    -- The rows first, the study and those that other rows name: a write that names one of them
    -- waits for the end of this one and then fails, never this deletion; a write that came before
    -- is removed with the rest. The server passes the member and the moment of the log line: it is
    -- trusted with them as with every other record it adds.
    SELECT t.security_id, s.symbol, t.created_by INTO v_security, v_symbol, v_created_by
    FROM studies t JOIN securities s ON s.id = t.security_id
    WHERE t.id = p_study FOR UPDATE OF t;
    IF NOT FOUND THEN
        RETURN false;
    END IF;
    PERFORM FROM study_revisions WHERE study_id = p_study FOR UPDATE;
    PERFORM FROM study_notes WHERE study_id = p_study FOR UPDATE;
    PERFORM FROM judgment_proposals WHERE study_id = p_study FOR UPDATE;
    PERFORM FROM study_edit_sessions WHERE study_id = p_study FOR UPDATE;
    -- Who may (E03-REQ-206): an administrator; or the author of a study that nobody ever
    -- validated, with the studies level. A closed account deletes nothing: no level, so the
    -- test below is false, never null.
    SELECT access_level INTO v_level FROM members WHERE id = p_member AND closed_at IS NULL;
    IF NOT (coalesce(v_level, '') = 'administrator' OR (
        coalesce(v_level, '') = 'studies' AND v_created_by = p_member AND NOT EXISTS (
            SELECT FROM study_validations v JOIN study_revisions r ON r.id = v.revision_id
            WHERE r.study_id = p_study)))
    THEN
        RAISE EXCEPTION 'this member may not delete the study of %', v_symbol
            USING ERRCODE = 'SD001';
    END IF;
    -- The edit hand (E03-REQ-208), as the server reads it: the latest session without an end.
    -- The server ended an idle one before; the caller's own does not stop the deletion.
    SELECT e.member_id, m.name INTO v_holder, v_holder_of
    FROM study_edit_sessions e JOIN members m ON m.id = e.member_id
    WHERE e.study_id = p_study
      AND NOT EXISTS (SELECT FROM study_edit_session_ends x WHERE x.session_id = e.id)
    ORDER BY e.started_at DESC, e.id DESC LIMIT 1;
    IF FOUND AND v_holder <> p_member THEN
        RAISE EXCEPTION 'another member edits the study of %', v_symbol
            USING ERRCODE = 'SD002', DETAIL = v_holder_of;
    END IF;
    IF EXISTS (SELECT FROM held_securities WHERE security_id = v_security) THEN
        RAISE EXCEPTION 'the portfolio holds %: its study cannot be deleted', v_symbol
            USING ERRCODE = 'SD003';
    END IF;
    INSERT INTO study_deletions (id, security_id, symbol, member_id, deleted_at, reason)
    VALUES (p_line, v_security, v_symbol, p_member, p_at, p_reason);

    DELETE FROM judgment_decisions
    WHERE proposal_id IN (SELECT id FROM judgment_proposals WHERE study_id = p_study)
       OR revision_id IN (SELECT id FROM study_revisions WHERE study_id = p_study);
    DELETE FROM judgment_proposals WHERE study_id = p_study;
    DELETE FROM study_concern_withdrawals
    WHERE note_id IN (SELECT id FROM study_notes WHERE study_id = p_study);
    -- A correction names the note it corrects: one statement removes both.
    DELETE FROM study_notes WHERE study_id = p_study;
    DELETE FROM study_validations
    WHERE revision_id IN (SELECT id FROM study_revisions WHERE study_id = p_study);
    DELETE FROM study_fact_decisions
    WHERE revision_id IN (SELECT id FROM study_revisions WHERE study_id = p_study);
    DELETE FROM study_revision_facts
    WHERE revision_id IN (SELECT id FROM study_revisions WHERE study_id = p_study);
    DELETE FROM study_archive_events WHERE study_id = p_study;
    DELETE FROM study_revisions WHERE study_id = p_study;
    DELETE FROM study_edit_activity
    WHERE session_id IN (SELECT id FROM study_edit_sessions WHERE study_id = p_study);
    DELETE FROM study_edit_session_ends
    WHERE session_id IN (SELECT id FROM study_edit_sessions WHERE study_id = p_study);
    DELETE FROM study_edit_sessions WHERE study_id = p_study;
    DELETE FROM study_folds WHERE study_id = p_study;
    DELETE FROM studies WHERE id = p_study;
    RETURN true;
END;
$$;
-- PostgreSQL lets every role run a new function: none but the application role may run this one.
REVOKE ALL ON FUNCTION delete_study(uuid, uuid, uuid, text, timestamptz) FROM PUBLIC;
