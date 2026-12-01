-- 6-7: offices — several teams per workspace. Existing agents and tasks move into a
-- default "개발 오피스" per workspace.
CREATE TABLE offices (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    name         text NOT NULL,
    template     text,  -- preset it was created from, if any
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, name)
);
INSERT INTO offices (workspace_id, name, template)
SELECT id, '개발 오피스', 'dev' FROM workspaces WHERE agents_seeded;

ALTER TABLE agents ADD COLUMN office_id uuid REFERENCES offices ON DELETE CASCADE;
UPDATE agents a SET office_id = o.id FROM offices o WHERE o.workspace_id = a.workspace_id;
ALTER TABLE agents ALTER COLUMN office_id SET NOT NULL;
ALTER TABLE agents DROP CONSTRAINT agents_workspace_id_name_key;
ALTER TABLE agents ADD CONSTRAINT agents_office_name UNIQUE (office_id, name);

ALTER TABLE tasks ADD COLUMN office_id uuid REFERENCES offices ON DELETE SET NULL;
UPDATE tasks t SET office_id = o.id FROM offices o WHERE o.workspace_id = t.workspace_id;
