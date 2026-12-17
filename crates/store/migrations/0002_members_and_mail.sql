-- Accounts that an administrator manages, and the e-mail settings.

ALTER TABLE members
    -- Given by an administrator: the member must choose their own at the next sign-in.
    ADD COLUMN password_temporary boolean NOT NULL DEFAULT false,
    -- A closed account stays, so that past records keep their author.
    ADD COLUMN closed_at timestamptz;
CREATE INDEX sessions_by_member ON sessions (member_id);

-- No author: the command on the machine did it.
ALTER TABLE account_events ALTER COLUMN author_id DROP NOT NULL;
-- The access level given, for the events that give one.
ALTER TABLE account_events ADD COLUMN access_level text;

-- Records are added, never changed: the latest one applies. The password is not here.
CREATE TABLE mail_settings (
    id         uuid PRIMARY KEY,
    host       text NOT NULL,
    port       integer NOT NULL CHECK (port BETWEEN 1 AND 65535),
    encryption text NOT NULL CHECK (encryption IN ('none', 'starttls', 'tls')),
    user_name  text,
    sender     text NOT NULL,
    author_id  uuid NOT NULL REFERENCES members (id),
    saved_at   timestamptz NOT NULL
);
