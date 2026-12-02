-- A deleted account takes the runners it paired with it (none can slip in between).
ALTER TABLE runners DROP CONSTRAINT runners_created_by_fkey,
    ADD CONSTRAINT runners_created_by_fkey FOREIGN KEY (created_by) REFERENCES users ON DELETE CASCADE;
