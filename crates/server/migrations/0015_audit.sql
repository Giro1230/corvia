-- Who changed what in a workspace: every successful change request, and joins by invite.
CREATE TABLE audit_log (
    id           bigserial PRIMARY KEY,
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    actor        uuid REFERENCES users ON DELETE SET NULL,
    action       text NOT NULL,            -- 'POST /tasks', 'join'
    params       jsonb NOT NULL DEFAULT '{}', -- path parameters: {"name": "reviewer"}
    at           timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_workspace ON audit_log (workspace_id, id DESC);
