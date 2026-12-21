-- The growth chart of a study draws one axis or separate axes, as each member chooses (story 3.11,
-- E03-REQ-147): `one`, the NAIC form's single grid, or `separate`, sales on the left and the
-- per-share values on the right. A display choice, like the number format.
ALTER TABLE members ADD COLUMN chart_axes text NOT NULL DEFAULT 'one'
    CHECK (chart_axes IN ('one', 'separate'));
