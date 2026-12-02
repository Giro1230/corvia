-- Who paired each runner, so removing a member also cuts off the runners they connected.
-- Runners paired before this have no owner and stay until deleted by hand.
ALTER TABLE pairing_codes ADD COLUMN created_by uuid REFERENCES users ON DELETE CASCADE;
ALTER TABLE runners ADD COLUMN created_by uuid REFERENCES users ON DELETE SET NULL;
