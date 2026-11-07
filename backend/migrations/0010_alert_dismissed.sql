-- Hiding acknowledged alerts from the history list (Clear). An alert that is
-- still active is hidden rather than deleted, so the engine can still record
-- when it clears and does not raise it again in the meantime.
ALTER TABLE alerts ADD COLUMN dismissed_at INTEGER;
