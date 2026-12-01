-- 6-6: workspace skills — written in the web or imported from GitHub, sent with every
-- run that uses them, so any runner can use them.
CREATE TABLE skills (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    name         text NOT NULL,
    description  text NOT NULL DEFAULT '',
    body         text NOT NULL,
    source       text,  -- where it was imported from, if anywhere
    updated_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, name)
);
ALTER TABLE workspaces ADD COLUMN skills_seeded boolean NOT NULL DEFAULT false;
