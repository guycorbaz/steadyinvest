-- Studies of securities, the facts each revision uses, and what each member folds. A study, its
-- revisions and the facts they use are history: records are added, never changed.

-- One study for each security (screens, section 4): a second creation opens the first.
CREATE TABLE studies (
    id                 uuid PRIMARY KEY,
    security_id        uuid NOT NULL UNIQUE REFERENCES securities (id),
    company_name       text,
    quote_currency     text NOT NULL,
    -- None when nothing says in which currency the statements are.
    statement_currency text,
    created_by         uuid NOT NULL REFERENCES members (id),
    created_at         timestamptz NOT NULL
);

-- Each revision keeps the whole set of judgments (AD-9). The latest number applies.
CREATE TABLE study_revisions (
    id         uuid PRIMARY KEY,
    study_id   uuid NOT NULL REFERENCES studies (id),
    number     integer NOT NULL CHECK (number >= 1),
    kind       text NOT NULL,
    -- The judgments, with their decimals as strings (AD-10).
    judgment   jsonb NOT NULL,
    rationale  text,
    author_id  uuid NOT NULL REFERENCES members (id),
    created_at timestamptz NOT NULL,
    UNIQUE (study_id, number)
);

-- The fact revisions that a study revision uses (AD-5, E03-REQ-25). Price and trailing earnings
-- follow the market and are not listed.
CREATE TABLE study_revision_facts (
    revision_id uuid NOT NULL REFERENCES study_revisions (id),
    fact_id     uuid NOT NULL REFERENCES facts (id),
    PRIMARY KEY (revision_id, fact_id)
);

-- Which sections of a study a member keeps folded (E03-REQ-22). A preference, so it changes.
CREATE TABLE study_folds (
    member_id uuid NOT NULL REFERENCES members (id),
    study_id  uuid NOT NULL REFERENCES studies (id),
    section   smallint NOT NULL CHECK (section BETWEEN 1 AND 5),
    folded    boolean NOT NULL,
    PRIMARY KEY (member_id, study_id, section)
);

-- How a member reads numbers (E03-REQ-29): 1'234.56, 1,234.56 or 1 234,56.
ALTER TABLE members ADD COLUMN number_format text NOT NULL DEFAULT 'apostrophe'
    CHECK (number_format IN ('apostrophe', 'comma', 'space'));

-- The member who asked for the fetch that brought a fact, or who typed it.
ALTER TABLE facts ADD COLUMN member_id uuid REFERENCES members (id);

-- The provider's code when it quotes the security in hundredths (GBX…): a price alone states no
-- currency, so a later price is converted by this code.
ALTER TABLE security_profiles ADD COLUMN listing_subunit text;
