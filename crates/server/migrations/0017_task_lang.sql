-- The language a task was written in: its prompts, runner messages and failures use it.
ALTER TABLE tasks ADD COLUMN lang text NOT NULL DEFAULT 'ko' CHECK (lang IN ('ko', 'en', 'ja'));
