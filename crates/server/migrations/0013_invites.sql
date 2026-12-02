-- R-6: invite links. The link carries a random token; only its sha256 is stored.
-- One use, seven days.
CREATE TABLE invites (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    token_hash   bytea NOT NULL UNIQUE,
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    role         text NOT NULL CHECK (role IN ('owner', 'member')),
    created_by   uuid REFERENCES users ON DELETE SET NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL DEFAULT now() + interval '7 days',
    used_at      timestamptz
);
CREATE INDEX invites_workspace ON invites (workspace_id) WHERE used_at IS NULL;
ALTER TABLE memberships ADD COLUMN joined_at timestamptz NOT NULL DEFAULT now();
