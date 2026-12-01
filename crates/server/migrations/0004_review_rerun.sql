-- 6-2: review agents, re-runs (several runs per task), cancel.

ALTER TABLE agents ADD COLUMN review boolean NOT NULL DEFAULT false;
-- the seeded default team's reviewer is a review agent
UPDATE agents SET review = true WHERE name = 'reviewer';

ALTER TABLE runs DROP CONSTRAINT runs_status_check;
ALTER TABLE runs ADD CONSTRAINT runs_status_check CHECK (status IN
    ('queued', 'running', 'done', 'failed', 'review', 'applying', 'applied', 'rejected', 'canceled'));

CREATE INDEX runs_task_latest ON runs (task_id, created_at DESC);
