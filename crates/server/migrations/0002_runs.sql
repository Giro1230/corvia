-- Step 3: agents, runners, tasks and their runs.

ALTER TABLE workspaces ADD COLUMN agents_seeded boolean NOT NULL DEFAULT false;

CREATE TABLE agents (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    name         text NOT NULL,
    description  text NOT NULL DEFAULT '',
    cli          text NOT NULL,
    model        text,
    skills       text[] NOT NULL DEFAULT '{}',
    timeout_secs integer,
    persona      text NOT NULL,
    version      integer NOT NULL DEFAULT 1,
    updated_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, name)
);

CREATE TABLE runners (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    name         text NOT NULL,
    token_hash   bytea NOT NULL UNIQUE,      -- sha256 of the runner token
    info         jsonb NOT NULL DEFAULT '{}', -- last hello: clis, skills, version
    last_seen_at timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE pairing_codes (
    code_hash    bytea PRIMARY KEY,
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    expires_at   timestamptz NOT NULL
);

CREATE TABLE tasks (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    body         text NOT NULL,
    created_by   uuid REFERENCES users ON DELETE SET NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX tasks_workspace ON tasks (workspace_id, created_at DESC);

CREATE TABLE runs (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id      uuid NOT NULL REFERENCES tasks ON DELETE CASCADE,
    workspace_id uuid NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    status       text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    runner_id    uuid REFERENCES runners ON DELETE SET NULL,
    agents       jsonb,  -- team snapshot sent to the runner: { name: Agent }
    plan         text,
    notice       text,   -- e.g. agents left out because their CLI is missing
    error        text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    started_at   timestamptz,
    finished_at  timestamptz
);
CREATE INDEX runs_task ON runs (task_id);
CREATE INDEX runs_queued ON runs (workspace_id, created_at) WHERE status = 'queued';

CREATE TABLE steps (
    run_id         uuid NOT NULL REFERENCES runs ON DELETE CASCADE,
    idx            integer NOT NULL,
    agent_name     text NOT NULL,
    agent_snapshot jsonb,  -- exact config this step ran with
    instruction    text NOT NULL,
    output         text,
    status         text NOT NULL DEFAULT 'running' CHECK (status IN ('running', 'done', 'failed')),
    started_at     timestamptz NOT NULL DEFAULT now(),
    finished_at    timestamptz,
    PRIMARY KEY (run_id, idx)
);
