-- 6-3: inbox items are derived from run state; "확인함" hides one.
ALTER TABLE runs ADD COLUMN dismissed_at timestamptz;
