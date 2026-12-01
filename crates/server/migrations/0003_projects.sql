-- Step 5: runs in a project (a git repo the runner allows) produce a branch to review.

ALTER TABLE tasks
    ADD COLUMN project_runner_id uuid REFERENCES runners ON DELETE SET NULL,
    ADD COLUMN project_name text;

ALTER TABLE runs
    ADD COLUMN branch      text,
    ADD COLUMN base_branch text,
    ADD COLUMN base_commit text,
    ADD COLUMN diff_stat   text,
    ADD COLUMN diff        text,
    ADD COLUMN result      text;  -- message from the last merge / discard

ALTER TABLE runs DROP CONSTRAINT runs_status_check;
ALTER TABLE runs ADD CONSTRAINT runs_status_check CHECK (status IN
    ('queued', 'running', 'done', 'failed', 'review', 'applying', 'applied', 'rejected'));
