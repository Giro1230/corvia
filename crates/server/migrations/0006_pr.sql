-- 6-4: a run's branch can become a pull request instead of a local merge.
ALTER TABLE runs ADD COLUMN pr_url text;
ALTER TABLE runs DROP CONSTRAINT runs_status_check;
ALTER TABLE runs ADD CONSTRAINT runs_status_check CHECK (status IN
    ('queued', 'running', 'done', 'failed', 'review', 'applying', 'applied', 'rejected', 'canceled', 'pr'));
