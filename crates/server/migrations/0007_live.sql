-- 6-5: what a running step has written and done so far (cleared when it finishes).
ALTER TABLE steps ADD COLUMN live text;
