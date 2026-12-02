-- One-off settings for a task ("this time, reviewer on claude"): { agent: { cli, model } }.
-- Kept on the task so a re-run uses them too; laid over the office's agents when dispatched.
ALTER TABLE tasks ADD COLUMN overrides jsonb NOT NULL DEFAULT '{}';
